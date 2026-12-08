#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Reputation.Resources;

/// <summary>
/// A named range of standing, such as hostile, neutral or friendly. It covers
/// <see cref="MinValue"/> up to the next tier's; the lowest tier also covers everything
/// below it.
/// </summary>
[GlobalClass]
public partial class ReputationTierDefinition : Resource
{
    [Export]
    public StringName Id { get; set; } = "";

    [Export]
    public string DisplayName { get; set; } = "";

    /// <summary>The lowest standing that is in this tier.</summary>
    [Export]
    public float MinValue { get; set; }
}
