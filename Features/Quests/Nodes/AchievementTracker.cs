#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Quests.Resources;
using Ouranos.Foundry.Features.Quests.Types;

namespace Ouranos.Foundry.Features.Quests.Nodes;

/// <summary>
/// Follows a list of achievements and unlocks each one once. They progress from the events
/// reported to it, which by default are the <see cref="NamedEvent"/>s published on the
/// <see cref="EventBus"/>.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class AchievementTracker : Node, ISaveable
{
    private const string ProgressKey = "progress";

    /// <summary>
    /// The achievements, each with an <c>Id</c> of its own. Read once, the first time the
    /// tracker is used.
    /// </summary>
    [Export]
    public Godot.Collections.Array<AchievementDefinition> Achievements { get; private set; } = [];

    /// <summary>
    /// Reports every <see cref="NamedEvent"/> published on the <see cref="EventBus"/> while
    /// the tracker is in the tree. Turn it off to call <see cref="Report"/> yourself.
    /// </summary>
    [Export]
    public bool ListenToEventBus { get; private set; } = true;

    /// <summary>
    /// The key a <c>SaveManager</c> stores the achievements under. Empty: this node's path.
    /// </summary>
    [Export]
    public string SaveKey { get; private set; } = "";

    /// <summary>
    /// <paramref name="progress"/> is the achievement's new progress, up to its <c>Target</c>.
    /// </summary>
    [Signal]
    public delegate void AchievementProgressedEventHandler(
        AchievementDefinition achievement,
        float progress
    );

    [Signal]
    public delegate void AchievementUnlockedEventHandler(AchievementDefinition achievement);

    /// <summary>
    /// Something about the achievements changed, a load included.
    /// </summary>
    [Signal]
    public delegate void AchievementsChangedEventHandler();

    private Dictionary<AchievementDefinition, ObjectiveProgress>? _progress;

    private Dictionary<AchievementDefinition, ObjectiveProgress> Progress =>
        _progress ??= CreateProgress();

    public override void _EnterTree()
    {
        if (ListenToEventBus)
        {
            // Ends by itself when this node exits the tree.
            EventBus.Subscribe<NamedEvent>(this, OnNamedEvent);
        }
    }

    public bool IsUnlocked(StringName id)
    {
        return Find(id) is { } achievement && Progress[achievement].IsComplete;
    }

    /// <summary>
    /// How far an achievement has come, from 0 to its <c>Target</c>. 0 for an unknown one.
    /// </summary>
    public float GetProgress(StringName id)
    {
        return Find(id) is { } achievement ? Progress[achievement].Value : 0;
    }

    /// <summary>
    /// Moves on every locked achievement that the event matches. Called for each
    /// <see cref="NamedEvent"/> on the bus while <see cref="ListenToEventBus"/> is on; call
    /// it yourself to report anything else, e.g. from your own typed events.
    /// </summary>
    public void Report(StringName eventName, Variant payload = default)
    {
        var changed = false;
        foreach (var (achievement, progress) in Progress)
        {
            // A complete one can't progress, so it isn't unlocked twice.
            if (
                achievement.Matches(eventName, payload)
                && progress.Apply(achievement.GetAmount(payload))
            )
            {
                changed = true;
                EmitSignal(SignalName.AchievementProgressed, achievement, progress.Value);
                if (progress.IsComplete)
                {
                    EmitSignal(SignalName.AchievementUnlocked, achievement);
                }
            }
        }

        if (changed)
        {
            EmitSignal(SignalName.AchievementsChanged);
        }
    }

    /// <summary>
    /// Unlocks an achievement directly, whatever its progress: for one without an event,
    /// such as finishing the story. Returns false if it's already unlocked or, with a
    /// warning, unknown.
    /// </summary>
    public bool Unlock(StringName id)
    {
        if (Find(id) is not { } achievement)
        {
            GD.PushWarning($"AchievementTracker '{Name}': no achievement '{id}' to unlock.");
            return false;
        }

        var progress = Progress[achievement];
        if (progress.IsComplete)
        {
            return false;
        }

        progress.Set(progress.Target);
        EmitSignal(SignalName.AchievementUnlocked, achievement);
        EmitSignal(SignalName.AchievementsChanged);
        return true;
    }

    /// <summary>
    /// The progress of every achievement.
    /// </summary>
    public virtual Godot.Collections.Dictionary<string, Variant> Save()
    {
        var values = new Godot.Collections.Dictionary<string, float>();
        foreach (var (achievement, progress) in Progress)
        {
            values[achievement.Id] = progress.Value;
        }

        return new() { [ProgressKey] = values };
    }

    /// <summary>
    /// Replaces every achievement's progress, without the signals of unlocking one.
    /// Achievements the save doesn't have start over.
    /// </summary>
    public virtual void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        var values = data.TryGetValue(ProgressKey, out var saved)
            ? saved.AsGodotDictionary<string, float>()
            : [];
        foreach (var (achievement, progress) in Progress)
        {
            progress.Set(values.GetValueOrDefault(achievement.Id));
        }

        EmitSignal(SignalName.AchievementsChanged);
    }

    private void OnNamedEvent(NamedEvent evt)
    {
        Report(evt.Name, evt.Payload);
    }

    private AchievementDefinition? Find(StringName id)
    {
        return Progress.Keys.FirstOrDefault(achievement => achievement.Id == id);
    }

    private Dictionary<AchievementDefinition, ObjectiveProgress> CreateProgress()
    {
        var progress = new Dictionary<AchievementDefinition, ObjectiveProgress>();
        var ids = new HashSet<StringName>();
        foreach (var achievement in Achievements)
        {
            if (achievement is null || achievement.Id.IsEmpty || !ids.Add(achievement.Id))
            {
                GD.PushError(
                    $"AchievementTracker '{Name}': skipped an achievement that is null, has no "
                        + $"Id or repeats another's ('{achievement?.Id}')."
                );
                continue;
            }

            progress[achievement] = new ObjectiveProgress(achievement.Mode, achievement.Target);
        }

        return progress;
    }
}
