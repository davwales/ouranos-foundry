#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Reputation.Resources;

/// <summary>
/// Something the player has a standing with: a region, a faction, a town, one character.
/// Scopes form a tree of any depth through <see cref="Parent"/>.
/// </summary>
[GlobalClass]
public partial class ReputationScopeDefinition : Resource
{
    /// <summary>Identifies the scope on a <c>ReputationManager</c> and in saves.</summary>
    [Export]
    public StringName Id { get; set; } = "";

    [Export]
    public string DisplayName { get; set; } = "";

    /// <summary>The scope this one belongs to. Null: a top-level scope.</summary>
    [Export]
    public ReputationScopeDefinition? Parent { get; set; }

    /// <summary>
    /// How much of the parent's standing carries down to this scope, and how much of a
    /// change here counts for the parent. 0 cuts the scope off from its parent.
    /// </summary>
    [Export(PropertyHint.Range, "0,1,0.01,or_greater")]
    public float InheritFactor { get; set; } = 0.5f;

    /// <summary>The scope's own standing before any change.</summary>
    [Export]
    public float BaseValue { get; set; }
}
