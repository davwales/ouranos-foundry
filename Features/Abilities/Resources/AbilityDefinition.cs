#nullable enable

using Godot;
using Ouranos.Foundry.Features.Abilities.Nodes;

namespace Ouranos.Foundry.Features.Abilities.Resources;

/// <summary>
/// Describes an ability: a spell, skill, attack, item use, purchase and so on. The
/// definition only says what it costs and how it recharges. What it does is up to your
/// game: react to <c>AbilityComponent.AbilityActivated</c>, or subclass this and override
/// <see cref="OnActivated"/>.
/// </summary>
[GlobalClass]
public partial class AbilityDefinition : Resource
{
    /// <summary>
    /// Identifies the ability on a component, which holds one ability per id.
    /// </summary>
    [Export]
    public StringName Id { get; set; } = "";

    [Export]
    public string DisplayName { get; set; } = "";

    [Export(PropertyHint.MultilineText)]
    public string Description { get; set; } = "";

    [Export]
    public Texture2D? Icon { get; set; }

    /// <summary>
    /// What one activation costs. The component asks your game whether it can be paid and
    /// to pay it; 0 is free.
    /// </summary>
    [Export(PropertyHint.Range, "0,100,0.01,or_greater")]
    public float Cost { get; set; }

    /// <summary>
    /// Which pool pays <see cref="Cost"/>, e.g. "mana", "health" or "gold". Free-form: only
    /// your game's cost code reads it.
    /// </summary>
    [Export]
    public StringName CostType { get; set; } = "";

    /// <summary>
    /// Time to restore one charge, in seconds, or in the unit you advance a manually
    /// updated component by. 0 means no cooldown.
    /// </summary>
    [Export(PropertyHint.Range, "0,3600,0.01,or_greater,suffix:s")]
    public double Cooldown { get; set; }

    /// <summary>
    /// How many activations can be stored up. Charges recharge one at a time.
    /// </summary>
    [Export(PropertyHint.Range, "1,10,1,or_greater")]
    public int MaxCharges { get; set; } = 1;

    /// <summary>
    /// The effect. Called when the ability activates, after its cost is paid and just
    /// before <c>AbilityActivated</c>. The definition is shared by every component, so keep
    /// per-owner state on the owner or the instance, not on the definition.
    /// </summary>
    public virtual void OnActivated(AbilityComponent component, AbilityInstance ability) { }
}
