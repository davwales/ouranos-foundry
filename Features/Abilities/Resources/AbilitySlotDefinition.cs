#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Abilities.Resources;

/// <summary>
/// One slot of an <c>AbilityLoadout</c>: a button on the action bar, a passive slot, an
/// ultimate slot and so on.
/// </summary>
[GlobalClass]
public partial class AbilitySlotDefinition : Resource
{
    /// <summary>
    /// Identifies the slot on its loadout, e.g. "primary" or "slot_1".
    /// </summary>
    [Export]
    public StringName Id { get; set; } = "";

    /// <summary>
    /// The slot only takes abilities whose <c>SlotKind</c> is the same, e.g. "passive".
    /// Empty: it takes any ability.
    /// </summary>
    [Export]
    public StringName Kind { get; set; } = "";
}
