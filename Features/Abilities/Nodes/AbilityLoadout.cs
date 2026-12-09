#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.Abilities.Resources;
using Ouranos.Foundry.Features.Abilities.Types;

namespace Ouranos.Foundry.Features.Abilities.Nodes;

/// <summary>
/// The abilities of an <see cref="AbilityComponent"/> that are equipped: a fixed set of
/// slots (an action bar, a four-button loadout, a passive slot) that each hold one of its
/// abilities or nothing. An ability sits in at most one slot.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class AbilityLoadout : Node, ISaveable
{
    private const string SlotsKey = "slots";

    /// <summary>
    /// The component whose abilities are equipped.
    /// </summary>
    [Export]
    public AbilityComponent? Target { get; private set; }

    /// <summary>
    /// The slots, in the order an <see cref="AbilityBar"/> shows them. Read once, the first
    /// time the loadout is used.
    /// </summary>
    [Export]
    public Godot.Collections.Array<AbilitySlotDefinition> Slots { get; private set; } = [];

    /// <summary>
    /// Puts every ability the component holds or is granted into the first free slot that
    /// accepts it, for games where the slots are only buttons. Turn it off when the player
    /// chooses what to equip.
    /// </summary>
    [Export]
    public bool AutoEquip { get; private set; } = true;

    /// <summary>
    /// While true, an ability that isn't equipped can't be activated: it fails with
    /// <see cref="AbilityFailureReason.Blocked"/>. Its cooldown keeps running.
    /// </summary>
    [Export]
    public bool RequireEquipped { get; private set; } = true;

    /// <summary>
    /// The key a <c>SaveManager</c> stores the loadout under. Empty: this node's path.
    /// </summary>
    [Export]
    public string SaveKey { get; private set; } = "";

    /// <summary>
    /// What a slot holds changed. <paramref name="ability"/> is null for an empty slot, and
    /// for one that names an ability the component doesn't hold.
    /// </summary>
    [Signal]
    public delegate void SlotChangedEventHandler(StringName slot, AbilityInstance? ability);

    private readonly Dictionary<string, AbilitySlotDefinition> _definitions = [];
    private Loadout? _loadout;
    private AbilityComponent? _component;

    private Loadout Loadout => _loadout ??= CreateLoadout();

    public override void _Ready()
    {
        Subscribe();
    }

    public override void _EnterTree()
    {
        // _Ready runs only once, so reconnect when the loadout is re-added to the tree.
        if (IsNodeReady())
        {
            Subscribe();
        }
    }

    public override void _ExitTree()
    {
        Unsubscribe();
    }

    /// <summary>
    /// Equips <paramref name="component"/>'s abilities from now on (null: nothing). Changing
    /// the component empties every slot.
    /// </summary>
    public void MonitorAbilityComponent(AbilityComponent? component)
    {
        if (Target != component)
        {
            Unsubscribe();
            Loadout.Clear();
            Target = component;
        }

        Subscribe();
    }

    /// <summary>
    /// The slot ids, in order.
    /// </summary>
    public StringName[] GetSlots()
    {
        return [.. Loadout.Slots.Select(static slot => new StringName(slot))];
    }

    /// <summary>
    /// The ability in the slot, or null if the slot is empty or doesn't exist.
    /// </summary>
    public AbilityInstance? GetSlot(StringName slot)
    {
        return Loadout.Get(slot) is { } id ? Target?.GetAbility(id) : null;
    }

    public bool IsEquipped(StringName id)
    {
        return Loadout.SlotOf(id) is not null;
    }

    /// <summary>
    /// True if <see cref="Equip"/> would succeed: the slot exists, the component holds the
    /// ability and the slot accepts it.
    /// </summary>
    public bool CanEquip(StringName slot, StringName id)
    {
        return Loadout.HasSlot(slot)
            && Target?.GetAbility(id) is { } ability
            && Accepts(_definitions[slot], ability);
    }

    /// <summary>
    /// Puts the ability in the slot. The ability the slot held is unequipped, and an ability
    /// that was in another slot moves, leaving that slot empty. Returns false, changing
    /// nothing, if <see cref="CanEquip"/> is false.
    /// </summary>
    public bool Equip(StringName slot, StringName id)
    {
        return CanEquip(slot, id) && Loadout.Equip(slot, id);
    }

    /// <summary>
    /// Empties the slot. Returns false if it held nothing.
    /// </summary>
    public bool Unequip(StringName slot)
    {
        return Loadout.Unequip(slot);
    }

    /// <summary>
    /// Exchanges what two slots hold; either may be empty. Returns false, changing nothing,
    /// if a slot doesn't exist, doesn't accept the other's ability, or both are empty.
    /// </summary>
    public bool Swap(StringName first, StringName second)
    {
        return CanMove(first, second) && CanMove(second, first) && Loadout.Swap(first, second);
    }

    /// <summary>
    /// Activates the ability in the slot, as <c>AbilityComponent.Activate</c> does. Returns
    /// false for an empty slot.
    /// </summary>
    public bool ActivateSlot(StringName slot)
    {
        return GetSlot(slot) is { } ability && Target is not null && Target.Activate(ability.Id);
    }

    /// <summary>
    /// The id in each occupied slot.
    /// </summary>
    public virtual Godot.Collections.Dictionary<string, Variant> Save()
    {
        var slots = new Godot.Collections.Dictionary<string, string>();
        foreach (var slot in Loadout.Slots)
        {
            if (Loadout.Get(slot) is { } id)
            {
                slots[slot] = id;
            }
        }

        return new() { [SlotsKey] = slots };
    }

    /// <summary>
    /// Replaces what every slot holds. Saved slots the loadout doesn't have are ignored. An
    /// ability the component doesn't hold yet keeps its slot and fills it once granted.
    /// </summary>
    public virtual void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        Loadout.Clear();
        if (!data.TryGetValue(SlotsKey, out var slots))
        {
            return;
        }

        foreach (var (slot, id) in slots.AsGodotDictionary<string, string>())
        {
            Loadout.Equip(slot, id);
        }
    }

    /// <summary>
    /// Whether the slot takes the ability. The default compares the slot's <c>Kind</c>, if
    /// it has one, with the definition's <c>SlotKind</c>. Must not change anything.
    /// </summary>
    protected virtual bool Accepts(AbilitySlotDefinition slot, AbilityInstance ability)
    {
        return slot.Kind.IsEmpty || slot.Kind == ability.Definition.SlotKind;
    }

    private Loadout CreateLoadout()
    {
        foreach (var slot in Slots)
        {
            if (slot is null || slot.Id.IsEmpty || !_definitions.TryAdd(slot.Id, slot))
            {
                GD.PushError(
                    $"AbilityLoadout '{Name}': skipped a slot that is null, has no Id or "
                        + $"repeats another's ('{slot?.Id}')."
                );
            }
        }

        var loadout = new Loadout(_definitions.Keys);
        loadout.SlotChanged += OnSlotChanged;
        return loadout;
    }

    // Whether what's in one slot, if anything, may go to the other.
    private bool CanMove(StringName from, StringName to)
    {
        return Loadout.Get(from) is { } id ? CanEquip(to, id) : Loadout.HasSlot(to);
    }

    private void Subscribe()
    {
        if (_component is not null || Target is not { } target || !IsInstanceValid(target))
        {
            return;
        }

        _component = target;
        target.AbilityGranted += OnAbilityGranted;
        target.AbilityRevoked += OnAbilityRevoked;
        target.UseChecks += AllowsUse;

        foreach (var ability in target.GetAbilities())
        {
            OnAbilityGranted(ability);
        }
    }

    private void Unsubscribe()
    {
        if (_component is not null && IsInstanceValid(_component))
        {
            _component.AbilityGranted -= OnAbilityGranted;
            _component.AbilityRevoked -= OnAbilityRevoked;
            _component.UseChecks -= AllowsUse;
        }

        _component = null;
    }

    private bool AllowsUse(AbilityInstance ability)
    {
        return !RequireEquipped || IsEquipped(ability.Id);
    }

    private void OnAbilityGranted(AbilityInstance ability)
    {
        if (Loadout.SlotOf(ability.Id) is { } equipped)
        {
            // The slot named the ability before it was held, e.g. from a loaded save.
            EmitSignal(SignalName.SlotChanged, new StringName(equipped), ability);
            return;
        }

        if (!AutoEquip)
        {
            return;
        }

        foreach (var slot in Loadout.Slots)
        {
            if (Loadout.Get(slot) is null && Equip(slot, ability.Id))
            {
                return;
            }
        }
    }

    private void OnAbilityRevoked(AbilityInstance ability)
    {
        if (Loadout.SlotOf(ability.Id) is { } slot)
        {
            Loadout.Unequip(slot);
        }
    }

    private void OnSlotChanged(string slot, string? previous, string? current)
    {
        // Whatever was holding the ability (a key, a bar button) was this slot's.
        if (previous is not null)
        {
            Target?.CancelCharge(previous);
        }

        var ability = current is null ? null : Target?.GetAbility(current);
        EmitSignal(SignalName.SlotChanged, new StringName(slot), NullableVariant.From(ability));
    }
}
