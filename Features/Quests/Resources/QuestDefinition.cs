#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Quests.Resources;

/// <summary>
/// A quest: a set of objectives that a <c>QuestTracker</c> follows until all are complete.
/// </summary>
[GlobalClass]
public partial class QuestDefinition : Resource
{
    /// <summary>
    /// Identifies the quest on a tracker and in a save.
    /// </summary>
    [Export]
    public StringName Id { get; set; } = "";

    [Export]
    public string Title { get; set; } = "";

    [Export(PropertyHint.MultilineText)]
    public string Description { get; set; } = "";

    /// <summary>
    /// Each needs an <c>Id</c> of its own within the quest. They progress in any order.
    /// </summary>
    [Export]
    public Godot.Collections.Array<ObjectiveDefinition> Objectives { get; set; } = [];
}
