#nullable enable

using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.Quests.Resources;
using Ouranos.Foundry.Features.Quests.Types;

namespace Ouranos.Foundry.Features.Quests.Nodes;

/// <summary>
/// Follows quests from start to completion. Objectives progress from the events reported
/// to it, which by default are the <see cref="NamedEvent"/>s published on the
/// <see cref="EventBus"/>; a quest completes when all of its objectives have.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class QuestTracker : Node, ISaveable
{
    private const string ActiveKey = "active";
    private const string CompletedKey = "completed";

    /// <summary>
    /// The quests the tracker knows, which a loaded save can refer to. <see cref="Start"/>
    /// adds to it.
    /// </summary>
    [Export]
    public Godot.Collections.Array<QuestDefinition> Quests { get; private set; } = [];

    /// <summary>
    /// Starts every quest in <see cref="Quests"/> that is neither active nor completed,
    /// when the tracker is ready and after a load. Turn it off when quests are handed out
    /// during the game.
    /// </summary>
    [Export]
    public bool AutoStart { get; private set; } = true;

    /// <summary>
    /// Reports every <see cref="NamedEvent"/> published on the <see cref="EventBus"/> while
    /// the tracker is in the tree. Turn it off to call <see cref="Report"/> yourself.
    /// </summary>
    [Export]
    public bool ListenToEventBus { get; private set; } = true;

    /// <summary>
    /// The key a <c>SaveManager</c> stores the quests under. Empty: this node's path.
    /// </summary>
    [Export]
    public string SaveKey { get; private set; } = "";

    [Signal]
    public delegate void QuestStartedEventHandler(QuestDefinition quest);

    /// <summary>
    /// <paramref name="progress"/> is the objective's new progress, up to its <c>Target</c>.
    /// </summary>
    [Signal]
    public delegate void ObjectiveProgressedEventHandler(
        QuestDefinition quest,
        ObjectiveDefinition objective,
        float progress
    );

    [Signal]
    public delegate void ObjectiveCompletedEventHandler(
        QuestDefinition quest,
        ObjectiveDefinition objective
    );

    [Signal]
    public delegate void QuestCompletedEventHandler(QuestDefinition quest);

    [Signal]
    public delegate void QuestAbandonedEventHandler(QuestDefinition quest);

    /// <summary>
    /// Something about the quests changed, a load included: the one signal a quest log
    /// needs to stay up to date.
    /// </summary>
    [Signal]
    public delegate void QuestsChangedEventHandler();

    // In the order they were started and completed.
    private readonly List<ActiveQuest> _active = [];
    private readonly List<string> _completed = [];

    public override void _EnterTree()
    {
        if (ListenToEventBus)
        {
            // Ends by itself when this node exits the tree.
            EventBus.Subscribe<NamedEvent>(this, OnNamedEvent);
        }
    }

    public override void _Ready()
    {
        if (AutoStart)
        {
            StartListed();
        }
    }

    /// <summary>
    /// Starts following the quest. Returns false if it's already active or completed, or,
    /// with an error, if it or one of its objectives has no <c>Id</c> of its own.
    /// </summary>
    public bool Start(QuestDefinition? quest)
    {
        if (!TryStart(quest))
        {
            return false;
        }

        EmitSignal(SignalName.QuestsChanged);
        return true;
    }

    /// <summary>
    /// Stops following an active quest and forgets its progress. Returns false if it isn't
    /// active.
    /// </summary>
    public bool Abandon(StringName id)
    {
        if (FindActive(id) is not { } quest)
        {
            return false;
        }

        _active.Remove(quest);
        EmitSignal(SignalName.QuestAbandoned, quest.Definition);
        EmitSignal(SignalName.QuestsChanged);
        return true;
    }

    public bool IsActive(StringName id)
    {
        return FindActive(id) is not null;
    }

    public bool IsCompleted(StringName id)
    {
        return _completed.Contains(id);
    }

    /// <summary>
    /// The active quests, in the order they were started.
    /// </summary>
    public QuestDefinition[] GetActiveQuests()
    {
        return [.. _active.Select(static quest => quest.Definition)];
    }

    /// <summary>
    /// The completed quests the tracker knows, in the order they were completed.
    /// </summary>
    public QuestDefinition[] GetCompletedQuests()
    {
        return [.. _completed.Select(FindDefinition).OfType<QuestDefinition>()];
    }

    /// <summary>
    /// How far an objective has come, from 0 to its <c>Target</c>. It's the target for a
    /// completed quest, and 0 for one that was never started or for an unknown objective.
    /// </summary>
    public float GetProgress(StringName quest, StringName objective)
    {
        if (FindActive(quest) is { } active)
        {
            var index = IndexOf(active.Definition, objective);
            return index < 0 ? 0 : active.Progress[index].Value;
        }

        if (IsCompleted(quest) && FindDefinition(quest) is { } definition)
        {
            var index = IndexOf(definition, objective);
            return index < 0 ? 0 : definition.Objectives[index].Target;
        }

        return 0;
    }

    /// <summary>
    /// Moves on every objective of the active quests that the event matches. Called for
    /// each <see cref="NamedEvent"/> on the bus while <see cref="ListenToEventBus"/> is on;
    /// call it yourself to report anything else, e.g. from your own typed events.
    /// </summary>
    public void Report(StringName eventName, Variant payload = default)
    {
        var changed = false;

        // Signal handlers may start or abandon quests, so iterate a snapshot.
        foreach (var quest in _active.ToArray())
        {
            var objectives = quest.Definition.Objectives;
            for (var i = 0; i < objectives.Count && _active.Contains(quest); i++)
            {
                if (objectives[i].Matches(eventName, payload))
                {
                    changed |= Apply(quest, i, objectives[i].GetAmount(payload));
                }
            }
        }

        if (changed)
        {
            EmitSignal(SignalName.QuestsChanged);
        }
    }

    /// <summary>
    /// Moves one objective of an active quest on directly, by <paramref name="amount"/>
    /// (or to it, for a <see cref="ObjectiveMode.Reach"/> objective): for objectives
    /// without an event, such as talking to a character. Returns whether it progressed.
    /// </summary>
    public bool Advance(StringName quest, StringName objective, float amount = 1)
    {
        if (FindActive(quest) is not { } active)
        {
            return false;
        }

        var index = IndexOf(active.Definition, objective);
        if (index < 0 || !Apply(active, index, amount))
        {
            return false;
        }

        EmitSignal(SignalName.QuestsChanged);
        return true;
    }

    /// <summary>
    /// The progress of every objective of the active quests, and the ids of the completed
    /// ones.
    /// </summary>
    public virtual Godot.Collections.Dictionary<string, Variant> Save()
    {
        var active = new Godot.Collections.Dictionary<string, Variant>();
        foreach (var quest in _active)
        {
            var progress = new Godot.Collections.Dictionary<string, float>();
            for (var i = 0; i < quest.Progress.Length; i++)
            {
                progress[quest.Definition.Objectives[i].Id] = quest.Progress[i].Value;
            }

            active[quest.Definition.Id] = progress;
        }

        return new() { [ActiveKey] = active, [CompletedKey] = _completed.ToArray() };
    }

    /// <summary>
    /// Replaces every quest's state, without the signals of starting or completing one.
    /// An active quest that isn't in <see cref="Quests"/> is dropped with a warning: start
    /// or list quests before loading a save that has them. One whose objectives are all done
    /// completes as usual at the end of the frame.
    /// </summary>
    public virtual void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        _active.Clear();
        _completed.Clear();

        if (data.TryGetValue(CompletedKey, out var completed))
        {
            _completed.AddRange(completed.AsStringArray());
        }

        foreach (var (id, progress) in data.GetDictionary<Variant>(ActiveKey))
        {
            if (FindDefinition(id) is not { } definition)
            {
                GD.PushWarning($"QuestTracker '{Name}': the saved quest '{id}' isn't known.");
                continue;
            }

            var quest = new ActiveQuest(definition);
            var values = progress.AsGodotDictionary<string, float>();
            for (var i = 0; i < quest.Progress.Length; i++)
            {
                quest.Progress[i].Set(values.GetValueOrDefault(definition.Objectives[i].Id));
            }

            _active.Add(quest);
        }

        if (AutoStart)
        {
            StartListed();
        }

        EmitSignal(SignalName.QuestsChanged);

        // Deferred, so that what a reward changes has been loaded by then too.
        CallDeferred(MethodName.CompleteLoaded);
    }

    // A quest saved between its last objective and its completion, or one whose targets were
    // lowered since: no event can move it on any more.
    private void CompleteLoaded()
    {
        var completed = _completed.Count;
        foreach (var quest in _active.ToArray())
        {
            CompleteIfDone(quest);
        }

        if (_completed.Count > completed)
        {
            EmitSignal(SignalName.QuestsChanged);
        }
    }

    private void OnNamedEvent(NamedEvent evt)
    {
        Report(evt.Name, evt.Payload);
    }

    private void StartListed()
    {
        var started = false;
        foreach (var quest in Quests.ToArray())
        {
            started |= TryStart(quest);
        }

        if (started)
        {
            EmitSignal(SignalName.QuestsChanged);
        }
    }

    private bool TryStart(QuestDefinition? quest)
    {
        if (!Validate(quest) || IsActive(quest.Id) || IsCompleted(quest.Id))
        {
            return false;
        }

        if (!Quests.Contains(quest))
        {
            Quests.Add(quest);
        }

        var active = new ActiveQuest(quest);
        _active.Add(active);
        EmitSignal(SignalName.QuestStarted, quest);
        CompleteIfDone(active);
        return true;
    }

    private bool Validate([NotNullWhen(true)] QuestDefinition? quest)
    {
        if (quest is null || quest.Id.IsEmpty)
        {
            GD.PushError($"QuestTracker '{Name}': a quest needs a definition with an Id.");
            return false;
        }

        var ids = new HashSet<StringName>();
        if (
            quest.Objectives.Any(objective =>
                objective is null || objective.Id.IsEmpty || !ids.Add(objective.Id)
            )
        )
        {
            GD.PushError(
                $"QuestTracker '{Name}': every objective of '{quest.Id}' needs an Id of its own."
            );
            return false;
        }

        return true;
    }

    // Returns whether the objective progressed.
    private bool Apply(ActiveQuest quest, int index, float amount)
    {
        var progress = quest.Progress[index];
        if (!progress.Apply(amount))
        {
            return false;
        }

        var objective = quest.Definition.Objectives[index];
        EmitSignal(SignalName.ObjectiveProgressed, quest.Definition, objective, progress.Value);
        if (progress.IsComplete)
        {
            EmitSignal(SignalName.ObjectiveCompleted, quest.Definition, objective);
            CompleteIfDone(quest);
        }

        return true;
    }

    private void CompleteIfDone(ActiveQuest quest)
    {
        // Unless a signal handler abandoned it meanwhile.
        if (quest.Progress.All(static progress => progress.IsComplete) && _active.Remove(quest))
        {
            _completed.Add(quest.Definition.Id);
            EmitSignal(SignalName.QuestCompleted, quest.Definition);
        }
    }

    private ActiveQuest? FindActive(StringName id)
    {
        return _active.Find(quest => quest.Definition.Id == id);
    }

    private QuestDefinition? FindDefinition(string id)
    {
        return Quests.FirstOrDefault(quest => quest is not null && quest.Id == id);
    }

    private static int IndexOf(QuestDefinition quest, StringName objective)
    {
        for (var i = 0; i < quest.Objectives.Count; i++)
        {
            if (quest.Objectives[i].Id == objective)
            {
                return i;
            }
        }

        return -1;
    }

    private sealed class ActiveQuest(QuestDefinition definition)
    {
        public QuestDefinition Definition { get; } = definition;

        // One per objective, in the definition's order.
        public ObjectiveProgress[] Progress { get; } =
        [
            .. definition.Objectives.Select(static objective => new ObjectiveProgress(
                objective.Mode,
                objective.Target
            )),
        ];
    }
}
