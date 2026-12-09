#nullable enable

using System.Collections.Generic;
using Godot;
using Ouranos.Foundry.Features.Quests.Resources;

namespace Ouranos.Foundry.Features.Quests.Nodes;

/// <summary>
/// Quest log: the quests of the monitored tracker, each with its title and a line per
/// objective showing how far it has come. Override <see cref="CreateEntry"/> to restyle it.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class QuestLog : VBoxContainer
{
    [Export]
    public QuestTracker? Target { get; private set; }

    /// <summary>
    /// Lists the completed quests after the active ones.
    /// </summary>
    [Export]
    public bool ShowCompleted { get; private set; } = true;

    private readonly List<Control> _entries = [];
    private QuestTracker? _tracker;

    public override void _Ready()
    {
        MonitorQuestTracker(Target);
    }

    public override void _ExitTree()
    {
        // The entries are leaving the tree with us, so they can't be removed now.
        ClearEntries();
        Unsubscribe();
    }

    public override void _EnterTree()
    {
        // _Ready runs only once, so reconnect when the log is re-added to the tree.
        if (IsNodeReady())
        {
            MonitorQuestTracker(IsInstanceValid(Target) ? Target : null);
        }
    }

    /// <summary>
    /// Shows <paramref name="tracker"/>'s quests from now on (null: nothing). It becomes
    /// <c>Target</c>, so the log reconnects to it after leaving and re-entering the tree.
    /// </summary>
    public void MonitorQuestTracker(QuestTracker? tracker)
    {
        Target = tracker;
        if (_tracker == tracker)
        {
            return;
        }

        Unsubscribe();
        _tracker = tracker;
        if (_tracker is not null)
        {
            _tracker.QuestsChanged += Rebuild;
        }

        Rebuild();
    }

    /// <summary>
    /// Builds the control shown for a quest. The default is a <see cref="VBoxContainer"/>
    /// with a label named "Title" and, for an active quest, a label per objective named
    /// after its id, dimmed once the objective is complete.
    /// </summary>
    protected virtual Control CreateEntry(QuestDefinition quest, bool isCompleted)
    {
        var title = string.IsNullOrEmpty(quest.Title) ? quest.Id.ToString() : quest.Title;
        var entry = new VBoxContainer();
        entry.AddChild(
            new Label { Name = "Title", Text = isCompleted ? $"{title} (completed)" : title }
        );
        if (isCompleted)
        {
            return entry;
        }

        foreach (var objective in quest.Objectives)
        {
            var progress = Target?.GetProgress(quest.Id, objective.Id) ?? 0;
            entry.AddChild(
                new Label
                {
                    Name = objective.Id.ToString(),
                    Text = FormatObjective(objective, progress),
                    Modulate =
                        progress >= objective.Target ? new Color(1, 1, 1, 0.5f) : Colors.White,
                }
            );
        }

        return entry;
    }

    /// <summary>
    /// "Slay wolves 2/5": the description (or the id, without one), then the progress for
    /// an objective that takes more than one step.
    /// </summary>
    public static string FormatObjective(ObjectiveDefinition objective, float progress)
    {
        var description = string.IsNullOrEmpty(objective.Description)
            ? objective.Id.ToString()
            : objective.Description;
        return objective.Target > 1
            ? $"{description} {progress:0.##}/{objective.Target:0.##}"
            : description;
    }

    private void Rebuild()
    {
        ClearEntries();
        if (_tracker is null)
        {
            return;
        }

        foreach (var quest in _tracker.GetActiveQuests())
        {
            AddEntry(CreateEntry(quest, isCompleted: false));
        }

        if (!ShowCompleted)
        {
            return;
        }

        foreach (var quest in _tracker.GetCompletedQuests())
        {
            AddEntry(CreateEntry(quest, isCompleted: true));
        }
    }

    private void AddEntry(Control entry)
    {
        _entries.Add(entry);
        AddChild(entry);
    }

    private void Unsubscribe()
    {
        if (_tracker is not null && IsInstanceValid(_tracker))
        {
            _tracker.QuestsChanged -= Rebuild;
        }

        _tracker = null;
    }

    private void ClearEntries()
    {
        // Not freed at once: the change may come from a handler inside an entry.
        foreach (var entry in _entries)
        {
            entry.QueueFree();
        }

        _entries.Clear();
    }
}
