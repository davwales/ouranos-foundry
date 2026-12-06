#nullable enable

using System;
using System.Collections.Generic;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Abilities.Resources;
using Ouranos.Foundry.Features.Abilities.Types;

namespace Ouranos.Foundry.Features.Abilities.Nodes;

/// <summary>
/// Holds the abilities of its owner, tracks their charges and cooldowns, and decides
/// whether one can activate. It doesn't know what any ability does or where its cost is
/// paid from: games react to its signals, or to the hook on <see cref="AbilityDefinition"/>.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class AbilityComponent : Node
{
    /// <summary>
    /// Granted when the component is ready.
    /// </summary>
    [Export]
    public Godot.Collections.Array<AbilityDefinition> Abilities { get; private set; } = [];

    [Export]
    public UpdateMode UpdateMode { get; private set; } = UpdateMode.Process;

    /// <summary>
    /// Whether the owner can afford <c>cost</c> (from <see cref="GetCost"/>) for the
    /// ability. Must not change anything: <see cref="CanActivate"/> calls it too. If null,
    /// every cost is affordable.
    /// </summary>
    public Func<AbilityInstance, float, bool>? CostCheck { get; set; }

    /// <summary>
    /// Deducts <c>cost</c> for the ability from whichever pool pays it. Called once per
    /// activation, after <see cref="CostCheck"/> passed.
    /// </summary>
    public Action<AbilityInstance, float>? CostPayer { get; set; }

    /// <summary>
    /// While false, every activation fails with <see cref="AbilityFailureReason.Blocked"/>.
    /// </summary>
    public bool IsEnabled { get; private set; } = true;

    [Signal]
    public delegate void AbilityGrantedEventHandler(AbilityInstance ability);

    [Signal]
    public delegate void AbilityRevokedEventHandler(AbilityInstance ability);

    [Signal]
    public delegate void AbilityActivatedEventHandler(AbilityInstance ability);

    [Signal]
    public delegate void ActivationFailedEventHandler(
        AbilityInstance ability,
        AbilityFailureReason reason
    );

    [Signal]
    public delegate void ChargeRestoredEventHandler(AbilityInstance ability);

    /// <summary>
    /// The ability went from no charges to at least one.
    /// </summary>
    [Signal]
    public delegate void AbilityReadyEventHandler(AbilityInstance ability);

    // In grant order, so UI lists abilities in the order they were gained.
    private readonly List<AbilityInstance> _abilities = [];

    public override void _Ready()
    {
        foreach (var definition in Abilities)
        {
            Grant(definition);
        }
    }

    public override void _Process(double delta)
    {
        if (UpdateMode == UpdateMode.Process)
        {
            Advance(delta);
        }
    }

    public override void _PhysicsProcess(double delta)
    {
        if (UpdateMode == UpdateMode.Physics)
        {
            Advance(delta);
        }
    }

    /// <summary>
    /// Adds the ability with every charge available. Returns its instance, the existing
    /// one if an ability with the same id is already granted, or null if the definition
    /// is invalid.
    /// </summary>
    public AbilityInstance? Grant(AbilityDefinition? definition)
    {
        if (definition is null)
        {
            GD.PushError($"AbilityComponent '{Name}': cannot grant a null ability.");
            return null;
        }

        if (definition.Id.IsEmpty)
        {
            GD.PushError(
                $"AbilityComponent '{Name}': ability '{definition.ResourcePath}' has no Id."
            );
            return null;
        }

        if (GetAbility(definition.Id) is { } existing)
        {
            return existing;
        }

        var ability = new AbilityInstance(definition);
        _abilities.Add(ability);
        EmitSignal(SignalName.AbilityGranted, ability);
        return ability;
    }

    /// <summary>
    /// Removes the ability with this id. Returns false if there is none.
    /// </summary>
    public bool Revoke(StringName id)
    {
        var ability = GetAbility(id);
        if (ability is null)
        {
            return false;
        }

        _abilities.Remove(ability);
        EmitSignal(SignalName.AbilityRevoked, ability);
        return true;
    }

    public bool HasAbility(StringName id)
    {
        return GetAbility(id) is not null;
    }

    public AbilityInstance? GetAbility(StringName id)
    {
        foreach (var ability in _abilities)
        {
            if (ability.Id == id)
            {
                return ability;
            }
        }

        return null;
    }

    /// <summary>
    /// A snapshot of the granted abilities in the order they were granted. It's safe to
    /// revoke abilities while iterating it.
    /// </summary>
    public AbilityInstance[] GetAbilities()
    {
        return [.. _abilities];
    }

    /// <summary>
    /// True if <see cref="Activate"/> would succeed right now. Changes nothing and emits
    /// nothing, so it's safe to call every frame.
    /// </summary>
    public bool CanActivate(StringName id)
    {
        return GetAbility(id) is { } ability && FindFailure(ability, out _) is null;
    }

    /// <summary>
    /// Activates the ability if it's allowed, has a charge and its cost can be paid, in
    /// that order: pays the cost, uses a charge, then runs the effect. Otherwise emits
    /// <c>ActivationFailed</c> with the first reason that applied and returns false.
    /// </summary>
    public bool Activate(StringName id)
    {
        var ability = GetAbility(id);
        if (ability is null)
        {
            GD.PushWarning($"AbilityComponent '{Name}': no ability '{id}' to activate.");
            return false;
        }

        if (FindFailure(ability, out var cost) is { } reason)
        {
            EmitSignal(SignalName.ActivationFailed, ability, (int)reason);
            return false;
        }

        if (cost > 0)
        {
            PayCost(ability, cost);
        }

        ability.Tracker.Duration = GetCooldown(ability);
        ability.Tracker.TryConsume();

        ability.Definition.OnActivated(this, ability);
        EmitSignal(SignalName.AbilityActivated, ability);
        return true;
    }

    /// <summary>
    /// Restores every charge of the ability at once.
    /// </summary>
    public void ResetCooldown(StringName id)
    {
        if (GetAbility(id) is { } ability)
        {
            var wasReady = ability.IsReady;
            EmitRestored(ability, ability.Tracker.Reset(), wasReady);
        }
    }

    /// <summary>
    /// Restores every charge of every ability at once.
    /// </summary>
    public void ResetCooldowns()
    {
        foreach (var ability in _abilities.ToArray())
        {
            ResetCooldown(ability.Id);
        }
    }

    /// <summary>
    /// Blocks (false) or allows every activation, e.g. for a silence, a stun or a cutscene.
    /// Cooldowns keep running while disabled.
    /// </summary>
    public void SetEnabled(bool isEnabled)
    {
        IsEnabled = isEnabled;
    }

    /// <summary>
    /// Counts the cooldowns down. Called automatically unless <see cref="UpdateMode"/> is
    /// <see cref="UpdateMode.Manual"/>.
    /// </summary>
    public void Advance(double delta)
    {
        if (delta <= 0 || !_abilities.Exists(static ability => ability.Tracker.IsRecharging))
        {
            return;
        }

        // Signal handlers may grant or revoke abilities, so iterate a snapshot.
        foreach (var ability in _abilities.ToArray())
        {
            if (!ability.Tracker.IsRecharging || !_abilities.Contains(ability))
            {
                continue;
            }

            // For the recharges that start during this step; the running one keeps its length.
            ability.Tracker.Duration = GetCooldown(ability);
            var wasReady = ability.IsReady;
            EmitRestored(ability, ability.Tracker.Advance(delta), wasReady);
        }
    }

    /// <summary>
    /// What activating the ability costs right now. Override for discounts or costs that
    /// grow with use.
    /// </summary>
    protected virtual float GetCost(AbilityInstance ability)
    {
        return ability.Definition.Cost;
    }

    /// <summary>
    /// How long the ability's next recharge takes. Read whenever a recharge starts, so
    /// override it for cooldown reduction.
    /// </summary>
    protected virtual double GetCooldown(AbilityInstance ability)
    {
        return ability.Definition.Cooldown;
    }

    /// <summary>
    /// Extra requirements: needs a target, not while airborne and so on. Returning false
    /// fails the activation with <see cref="AbilityFailureReason.Blocked"/>. Must not
    /// change anything: <see cref="CanActivate"/> calls it too.
    /// </summary>
    protected virtual bool CanUse(AbilityInstance ability)
    {
        return true;
    }

    /// <summary>
    /// Whether <paramref name="cost"/> (always above 0) can be paid. The default asks
    /// <see cref="CostCheck"/>.
    /// </summary>
    protected virtual bool CanPayCost(AbilityInstance ability, float cost)
    {
        return CostCheck?.Invoke(ability, cost) ?? true;
    }

    /// <summary>
    /// Pays <paramref name="cost"/> (always above 0). The default calls
    /// <see cref="CostPayer"/>.
    /// </summary>
    protected virtual void PayCost(AbilityInstance ability, float cost)
    {
        CostPayer?.Invoke(ability, cost);
    }

    private AbilityFailureReason? FindFailure(AbilityInstance ability, out float cost)
    {
        cost = 0;
        if (!IsEnabled || !CanUse(ability))
        {
            return AbilityFailureReason.Blocked;
        }

        if (!ability.IsReady)
        {
            return AbilityFailureReason.OnCooldown;
        }

        cost = GetCost(ability);
        if (cost > 0 && !CanPayCost(ability, cost))
        {
            return AbilityFailureReason.CannotPay;
        }

        return null;
    }

    private void EmitRestored(AbilityInstance ability, int restored, bool wasReady)
    {
        for (var i = 0; i < restored; i++)
        {
            EmitSignal(SignalName.ChargeRestored, ability);
        }

        if (restored > 0 && !wasReady)
        {
            EmitSignal(SignalName.AbilityReady, ability);
        }
    }
}
