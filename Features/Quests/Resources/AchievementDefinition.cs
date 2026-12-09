#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Quests.Resources;

/// <summary>
/// An objective that stands on its own: an <c>AchievementTracker</c> follows it from the
/// start and unlocks it once. Its <c>Description</c> says how to earn it.
/// </summary>
[GlobalClass]
public partial class AchievementDefinition : ObjectiveDefinition
{
    [Export]
    public string Title { get; set; } = "";

    [Export]
    public Texture2D? Icon { get; set; }
}
