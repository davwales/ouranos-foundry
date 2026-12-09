#nullable enable

using Godot;
using Ouranos.Foundry.Features.Abilities.Nodes;
using Ouranos.Foundry.Features.Abilities.Types;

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
    /// How long the ability must be held (<c>BeginCharge</c>) before releasing it
    /// activates it. Released sooner, the hold is cancelled.
    /// </summary>
    [Export(PropertyHint.Range, "0,10,0.01,or_greater,suffix:s")]
    public double MinChargeTime { get; set; }

    /// <summary>
    /// The hold time at which the charge is full. With 0 the ability can be held without
    /// limit and its charge is always 1.
    /// </summary>
    [Export(PropertyHint.Range, "0,10,0.01,or_greater,suffix:s")]
    public double MaxChargeTime { get; set; }

    /// <summary>
    /// How <see cref="Cost"/> is paid: in full or scaled by the charge when the ability
    /// activates, or per second while it's held.
    /// </summary>
    [Export]
    public ChargeCostMode CostMode { get; set; }

    /// <summary>
    /// Which slots of an <c>AbilityLoadout</c> take the ability: those of the same
    /// <c>Kind</c>, e.g. "passive", and those without one. Free-form.
    /// </summary>
    [Export]
    public StringName SlotKind { get; set; } = "";

    /// <summary>
    /// True if the ability is meant to be held and released (<c>BeginCharge</c> and
    /// <c>ReleaseCharge</c>) rather than activated at once.
    /// </summary>
    public bool IsCharged =>
        MinChargeTime > 0 || MaxChargeTime > 0 || CostMode == ChargeCostMode.Drained;

    /// <summary>
    /// The effect. Called when the ability activates, after its cost is paid and just
    /// before <c>AbilityActivated</c>; <c>ability.Charge</c> says how far it was charged. The definition is shared by every component, so keep
    /// per-owner state on the owner or the instance, not on the definition.
    /// </summary>
    public virtual void OnActivated(AbilityComponent component, AbilityInstance ability) { }
}
