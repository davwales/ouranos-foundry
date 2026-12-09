#nullable enable

using System;
using System.Collections.Generic;

namespace Ouranos.Foundry.Features.Abilities.Types;

/// <summary>
/// A fixed set of named slots that each hold one id or nothing: the logic behind the
/// <c>AbilityLoadout</c> node. An id sits in at most one slot.
/// </summary>
public sealed class Loadout
{
    private readonly List<string> _slots = [];
    private readonly Dictionary<string, string> _equipped = [];

    /// <summary>
    /// Empty and repeated names are left out.
    /// </summary>
    public Loadout(IEnumerable<string> slots)
    {
        foreach (var slot in slots)
        {
            if (slot.Length > 0 && !_slots.Contains(slot))
            {
                _slots.Add(slot);
            }
        }
    }

    /// <summary>
    /// A slot went from holding <c>previous</c> to holding <c>current</c>; null is nothing.
    /// Raised once per slot, after the whole change was made.
    /// </summary>
    public event Action<string, string?, string?>? SlotChanged;

    public IReadOnlyList<string> Slots => _slots;

    public bool HasSlot(string slot)
    {
        return _slots.Contains(slot);
    }

    /// <summary>
    /// The id in the slot, or null if the slot is empty or doesn't exist.
    /// </summary>
    public string? Get(string slot)
    {
        return _equipped.GetValueOrDefault(slot);
    }

    /// <summary>
    /// The slot holding the id, or null if it isn't equipped.
    /// </summary>
    public string? SlotOf(string id)
    {
        foreach (var (slot, equipped) in _equipped)
        {
            if (equipped == id)
            {
                return slot;
            }
        }

        return null;
    }

    /// <summary>
    /// Puts the id in the slot, replacing what was there. An id that was in another slot
    /// moves, leaving that slot empty. Returns false if there is no such slot or the id is
    /// empty.
    /// </summary>
    public bool Equip(string slot, string id)
    {
        if (!HasSlot(slot) || id.Length == 0)
        {
            return false;
        }

        var source = SlotOf(id);
        if (source == slot)
        {
            return true;
        }

        var replaced = Get(slot);
        _equipped[slot] = id;
        if (source is not null)
        {
            _equipped.Remove(source);
            SlotChanged?.Invoke(source, id, null);
        }

        SlotChanged?.Invoke(slot, replaced, id);
        return true;
    }

    /// <summary>
    /// Empties the slot. Returns false if it held nothing.
    /// </summary>
    public bool Unequip(string slot)
    {
        if (!_equipped.Remove(slot, out var id))
        {
            return false;
        }

        SlotChanged?.Invoke(slot, id, null);
        return true;
    }

    /// <summary>
    /// Exchanges what two slots hold; either may be empty. Returns false if a slot doesn't
    /// exist or there is nothing to exchange.
    /// </summary>
    public bool Swap(string first, string second)
    {
        var (inFirst, inSecond) = (Get(first), Get(second));
        if (!HasSlot(first) || !HasSlot(second) || inFirst == inSecond)
        {
            return false;
        }

        Set(first, inSecond);
        Set(second, inFirst);
        SlotChanged?.Invoke(first, inFirst, inSecond);
        SlotChanged?.Invoke(second, inSecond, inFirst);
        return true;
    }

    /// <summary>
    /// Empties every slot.
    /// </summary>
    public void Clear()
    {
        foreach (var slot in _slots)
        {
            Unequip(slot);
        }
    }

    private void Set(string slot, string? id)
    {
        if (id is null)
        {
            _equipped.Remove(slot);
        }
        else
        {
            _equipped[slot] = id;
        }
    }
}
