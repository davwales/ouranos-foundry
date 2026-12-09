#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Features.Abilities.Resources;
using Ouranos.Foundry.Features.Abilities.Types;

namespace Ouranos.Foundry.Features.Abilities.Nodes;

/// <summary>
/// Ability bar: one button per ability on the monitored component, or per slot of the
/// monitored loadout, showing its icon (or name, without one), a cooldown sweep, the
/// remaining time and the charge count, with the description as a tooltip. Pressing a
/// button activates its ability; a charged ability is held while its button is, and shows
/// how far it's charged. Override <see cref="CreateEntry"/>,
/// <see cref="CreateEmptyEntry"/> and <see cref="UpdateEntry"/> to restyle it.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class AbilityBar : HBoxContainer
{
    [Export]
    public AbilityComponent? Target { get; private set; }

    /// <summary>
    /// If set, the bar shows this loadout's slots, in order and with the empty ones,
    /// instead of every ability of <see cref="Target"/>.
    /// </summary>
    [Export]
    public AbilityLoadout? Loadout { get; private set; }

    [Export]
    public Vector2 IconSize { get; private set; } = new(48, 48);

    /// <summary>
    /// False makes the bar display only, for games that activate abilities from input
    /// actions instead.
    /// </summary>
    [Export]
    public bool Clickable { get; private set; } = true;

    private readonly Dictionary<AbilityInstance, Control> _entries = [];

    // While a loadout is monitored instead: every slot's entry, the empty ones included.
    private readonly Dictionary<StringName, Control> _slotEntries = [];
    private AbilityComponent? _component;
    private AbilityLoadout? _loadout;

    // The component the entries activate.
    private AbilityComponent? Component => _loadout is null ? _component : _loadout.Target;

    public override void _Ready()
    {
        MonitorExports();
    }

    public override void _ExitTree()
    {
        // The entries are leaving the tree with us, so they can't be removed now.
        ClearEntries();
        Unsubscribe();
    }

    public override void _EnterTree()
    {
        // _Ready runs only once, so reconnect when the bar is re-added to the tree.
        if (IsNodeReady())
        {
            MonitorExports();
        }
    }

    public override void _Process(double delta)
    {
        foreach (var (ability, entry) in _entries)
        {
            UpdateEntry(entry, ability);
        }

        foreach (var (slot, entry) in _slotEntries)
        {
            if (_loadout?.GetSlot(slot) is { } ability)
            {
                UpdateEntry(entry, ability);
            }
        }
    }

    /// <summary>
    /// Shows <paramref name="component"/>'s abilities from now on (null: nothing). It becomes
    /// <c>Target</c>, so the bar reconnects to it after leaving and re-entering the tree.
    /// </summary>
    public void MonitorAbilityComponent(AbilityComponent? component)
    {
        Target = component;
        Loadout = null;
        if (_component == component && _loadout is null)
        {
            return;
        }

        Unsubscribe();
        ClearEntries();
        _component = component;

        if (_component is null)
        {
            return;
        }

        _component.AbilityGranted += OnAbilityGranted;
        _component.AbilityRevoked += OnAbilityRevoked;

        foreach (var ability in _component.GetAbilities())
        {
            OnAbilityGranted(ability);
        }
    }

    /// <summary>
    /// Shows <paramref name="loadout"/>'s slots from now on, and activates the abilities of
    /// its <c>Target</c>. It becomes <c>Loadout</c>, so the bar reconnects to it after
    /// leaving and re-entering the tree.
    /// </summary>
    public void MonitorLoadout(AbilityLoadout loadout)
    {
        Loadout = loadout;
        if (_loadout == loadout)
        {
            return;
        }

        Unsubscribe();
        ClearEntries();
        _loadout = loadout;
        _loadout.SlotChanged += OnSlotChanged;

        foreach (var slot in _loadout.GetSlots())
        {
            OnSlotChanged(slot, _loadout.GetSlot(slot));
        }
    }

    /// <summary>
    /// Builds the control shown for an ability. The default is a <see cref="Button"/> with
    /// the icon (or the display name, if there's no icon) that activates the ability when
    /// <see cref="Clickable"/> (a charged ability is held while the button is). Over it lie
    /// a <see cref="ColorRect"/> named "Sweep" that covers the part of the cooldown still
    /// to go, one named "Charge" that fills along the bottom while the ability is held,
    /// and a label named "Label".
    /// </summary>
    protected virtual Control CreateEntry(AbilityInstance ability)
    {
        var definition = ability.Definition;
        var button = new Button
        {
            CustomMinimumSize = IconSize,
            TooltipText = TooltipFor(definition),
            FocusMode = Clickable ? FocusModeEnum.All : FocusModeEnum.None,
        };

        if (definition.Icon is not null)
        {
            button.Icon = definition.Icon;
            button.ExpandIcon = true;
            button.IconAlignment = HorizontalAlignment.Center;
        }
        else
        {
            button.Text = NameOf(definition);
        }

        // Statement lambdas: a Callable can't return the bool? these calls produce.
        var id = ability.Id;
        if (Clickable && definition.IsCharged)
        {
            button.Connect(
                BaseButton.SignalName.ButtonDown,
                Callable.From(() =>
                {
                    Component?.BeginCharge(id);
                })
            );
            button.Connect(
                BaseButton.SignalName.ButtonUp,
                Callable.From(() =>
                {
                    Component?.ReleaseCharge(id);
                })
            );
        }
        else if (Clickable)
        {
            button.Connect(
                BaseButton.SignalName.Pressed,
                Callable.From(() =>
                {
                    Component?.Activate(id);
                })
            );
        }

        var sweep = new ColorRect
        {
            Name = "Sweep",
            Color = new Color(0, 0, 0, 0.6f),
            MouseFilter = MouseFilterEnum.Ignore,
        };
        sweep.SetAnchorsAndOffsetsPreset(LayoutPreset.FullRect);
        button.AddChild(sweep);

        var charge = new ColorRect
        {
            Name = "Charge",
            Color = new Color(1, 1, 1, 0.8f),
            MouseFilter = MouseFilterEnum.Ignore,
        };
        charge.SetAnchorsAndOffsetsPreset(LayoutPreset.FullRect);
        charge.SetAnchor(Side.Top, 0.85f);
        button.AddChild(charge);

        var label = new Label
        {
            Name = "Label",
            HorizontalAlignment = HorizontalAlignment.Right,
            VerticalAlignment = VerticalAlignment.Bottom,
            MouseFilter = MouseFilterEnum.Ignore,
        };
        label.SetAnchorsAndOffsetsPreset(LayoutPreset.FullRect, margin: 2);
        button.AddChild(label);

        return button;
    }

    /// <summary>
    /// Builds the control shown for a loadout slot that holds nothing. The default is a
    /// disabled <see cref="Button"/> of the same size as the others.
    /// </summary>
    protected virtual Control CreateEmptyEntry(StringName slot)
    {
        return new Button
        {
            CustomMinimumSize = IconSize,
            TooltipText = slot,
            Disabled = true,
            FocusMode = FocusModeEnum.None,
        };
    }

    /// <summary>
    /// Refreshes an entry every frame. The default disables the button while the ability
    /// can't activate, shrinks the "Sweep" child as the cooldown progresses, widens the
    /// "Charge" child with the charge while the ability is held and writes the charge count
    /// and remaining time into the "Label" child.
    /// </summary>
    protected virtual void UpdateEntry(Control entry, AbilityInstance ability)
    {
        if (entry is BaseButton button)
        {
            // Never while held: a disabled button doesn't report its release.
            button.Disabled = !ability.IsCharging && !(Component?.CanActivate(ability.Id) ?? false);
        }

        if (entry.GetNodeOrNull<Control>("Charge") is { } charge)
        {
            charge.Visible = ability.IsCharging;
            charge.SetAnchor(Side.Right, ability.Charge, keepOffset: true);
        }

        if (entry.GetNodeOrNull<Control>("Sweep") is { } sweep)
        {
            sweep.SetAnchor(Side.Top, (float)ability.CooldownProgress, keepOffset: true);
        }

        if (entry.GetNodeOrNull<Label>("Label") is { } label)
        {
            label.Text = FormatLabel(ability);
        }
    }

    /// <summary>
    /// "x2 4.2": the charge count for abilities with several charges, then the time until
    /// the next charge while recharging, rounded up to whole units from 10 upwards.
    /// </summary>
    public static string FormatLabel(AbilityInstance ability)
    {
        var charges = ability.MaxCharges > 1 ? $"x{ability.Charges}" : "";
        var remaining = ability.CooldownRemaining;
        if (remaining <= 0)
        {
            return charges;
        }

        // From 9.95 one decimal would round up to "10.0", so switch to whole units there.
        var time = remaining >= 9.95 ? $"{Math.Ceiling(remaining):0}" : $"{remaining:0.0}";
        return charges.Length > 0 ? $"{charges} {time}" : time;
    }

    private static string NameOf(AbilityDefinition definition)
    {
        return string.IsNullOrEmpty(definition.DisplayName)
            ? definition.Id.ToString()
            : definition.DisplayName;
    }

    private static string TooltipFor(AbilityDefinition definition)
    {
        var tooltip = NameOf(definition);
        if (!string.IsNullOrEmpty(definition.Description))
        {
            tooltip += $"\n{definition.Description}";
        }

        if (definition.Cost > 0)
        {
            var cost = $"{definition.Cost:0.##} {definition.CostType}".TrimEnd();
            tooltip += definition.CostMode switch
            {
                ChargeCostMode.Scaled => $"\nCost: up to {cost}",
                ChargeCostMode.Drained => $"\nCost: {cost} per second",
                _ => $"\nCost: {cost}",
            };
        }

        if (definition.Cooldown > 0)
        {
            tooltip += $"\nCooldown: {definition.Cooldown:0.##}";
        }

        return tooltip;
    }

    private void OnAbilityGranted(AbilityInstance ability)
    {
        if (_entries.ContainsKey(ability))
        {
            return;
        }

        var entry = CreateEntry(ability);
        _entries[ability] = entry;
        AddChild(entry);
        UpdateEntry(entry, ability);
    }

    private void OnAbilityRevoked(AbilityInstance ability)
    {
        // Not freed at once: the revoke may come from a handler of this entry's own press.
        if (_entries.Remove(ability, out var entry))
        {
            entry.QueueFree();
        }
    }

    private void OnSlotChanged(StringName slot, AbilityInstance? ability)
    {
        // Only this slot's entry is replaced, so a button held in another slot stays held.
        var entry = ability is null ? CreateEmptyEntry(slot) : CreateEntry(ability);
        AddChild(entry);
        if (_slotEntries.TryGetValue(slot, out var previous))
        {
            MoveChild(entry, previous.GetIndex());
            previous.QueueFree();
        }

        _slotEntries[slot] = entry;
        if (ability is not null)
        {
            UpdateEntry(entry, ability);
        }
    }

    private void MonitorExports()
    {
        if (Loadout is { } loadout && IsInstanceValid(loadout))
        {
            MonitorLoadout(loadout);
        }
        else
        {
            MonitorAbilityComponent(IsInstanceValid(Target) ? Target : null);
        }
    }

    private void Unsubscribe()
    {
        if (_component is not null && IsInstanceValid(_component))
        {
            _component.AbilityGranted -= OnAbilityGranted;
            _component.AbilityRevoked -= OnAbilityRevoked;
        }

        if (_loadout is not null && IsInstanceValid(_loadout))
        {
            _loadout.SlotChanged -= OnSlotChanged;
        }

        _component = null;
        _loadout = null;
    }

    private void ClearEntries()
    {
        foreach (var entry in _entries.Values.Concat(_slotEntries.Values))
        {
            entry.QueueFree();
        }

        _entries.Clear();
        _slotEntries.Clear();
    }
}
