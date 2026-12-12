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
    /// activation (or once per step while a <see cref="ChargeCostMode.Drained"/> ability is
    /// held), after <see cref="CostCheck"/> passed.
    /// </summary>
    public Action<AbilityInstance, float>? CostPayer { get; set; }

    /// <summary>
    /// Requirements set by other nodes, such as an <see cref="AbilityLoadout"/> that only
    /// allows equipped abilities: unless every subscriber returns true, the activation
    /// fails with <see cref="AbilityFailureReason.Blocked"/>. A check must not change
    /// anything: <see cref="CanActivate"/> runs it too.
    /// </summary>
    public event Func<AbilityInstance, bool>? UseChecks;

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

    /// <summary>
    /// A use of the ability came back off cooldown. Unrelated to holding it.
    /// </summary>
    [Signal]
    public delegate void ChargeRestoredEventHandler(AbilityInstance ability);

    /// <summary>
    /// The ability started being held (<see cref="BeginCharge"/>).
    /// </summary>
    [Signal]
    public delegate void ChargeStartedEventHandler(AbilityInstance ability);

    /// <summary>
    /// The hold ended without activating: <see cref="CancelCharge(StringName)"/>, a release before
    /// <c>MinChargeTime</c>, or the ability was revoked.
    /// </summary>
    [Signal]
    public delegate void ChargeCancelledEventHandler(AbilityInstance ability);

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

        CancelCharge(ability);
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

        return TryActivate(ability);
    }

    /// <summary>
    /// Starts holding the ability if <see cref="Activate"/> would be allowed right now;
    /// otherwise emits <c>ActivationFailed</c> and returns false. While held, its
    /// <c>Charge</c> grows until <see cref="ReleaseCharge(StringName)"/> activates it.
    /// Returns false, with no signal, if it's already held.
    /// </summary>
    public bool BeginCharge(StringName id)
    {
        var ability = GetAbility(id);
        if (ability is null)
        {
            GD.PushWarning($"AbilityComponent '{Name}': no ability '{id}' to charge.");
            return false;
        }

        if (ability.IsCharging)
        {
            return false;
        }

        ability.ChargeTracker.Reset();
        ability.ChargeTracker.MinTime = ability.Definition.MinChargeTime;
        ability.ChargeTracker.MaxTime = ability.Definition.MaxChargeTime;
        if (FindFailure(ability, out _) is { } reason)
        {
            EmitSignal(SignalName.ActivationFailed, ability, (int)reason);
            return false;
        }

        ability.ChargeTracker.Begin();
        EmitSignal(SignalName.ChargeStarted, ability);
        return true;
    }

    /// <summary>
    /// Stops holding the ability and activates it at the charge it reached, exactly as
    /// <see cref="Activate"/> would. A hold shorter than <c>MinChargeTime</c> is cancelled
    /// instead. Returns whether the ability activated.
    /// </summary>
    public bool ReleaseCharge(StringName id)
    {
        return GetAbility(id) is { } ability && ReleaseCharge(ability);
    }

    /// <summary>
    /// Stops holding the ability without activating it. Returns false if it wasn't held.
    /// </summary>
    public bool CancelCharge(StringName id)
    {
        return GetAbility(id) is { } ability && CancelCharge(ability);
    }

    /// <summary>
    /// Restores every charge of the ability at once.
    /// </summary>
    public void ResetCooldown(StringName id)
    {
        if (GetAbility(id) is { } ability)
        {
            ResetCooldown(ability);
        }
    }

    /// <summary>
    /// Restores every charge of every ability at once.
    /// </summary>
    public void ResetCooldowns()
    {
        // Signal handlers may grant or revoke abilities, so iterate a snapshot.
        foreach (var ability in _abilities.ToArray())
        {
            if (_abilities.Contains(ability))
            {
                ResetCooldown(ability);
            }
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
    /// Counts the cooldowns down and the held abilities up. Called automatically unless
    /// <see cref="UpdateMode"/> is <see cref="UpdateMode.Manual"/>.
    /// </summary>
    public void Advance(double delta)
    {
        if (
            delta <= 0
            || !_abilities.Exists(static ability =>
                ability.Tracker.IsRecharging || ability.IsCharging
            )
        )
        {
            return;
        }

        // Signal handlers may grant or revoke abilities, so iterate a snapshot.
        foreach (var ability in _abilities.ToArray())
        {
            // Only a granted ability is held: revoking it cancels the hold.
            if (ability.IsCharging)
            {
                AdvanceCharge(ability, delta);
            }

            if (!ability.Tracker.IsRecharging || !_abilities.Contains(ability))
            {
                continue;
            }

            // For the recharges that start during this step; the running one keeps its length.
            ability.Tracker.Duration = GetCooldown(ability);
            EmitRestored(ability, ability.Tracker.Advance(delta));
        }
    }

    /// <summary>
    /// What the ability costs at <paramref name="charge"/> (0..1, the instance's
    /// <c>Charge</c>): the definition's <c>Cost</c>, times the charge when its <c>CostMode</c> is
    /// <see cref="ChargeCostMode.Scaled"/>. For <see cref="ChargeCostMode.Drained"/> it's
    /// the cost per second of holding. Override for discounts, costs that grow with use or
    /// your own charge curve.
    /// </summary>
    protected virtual float GetCost(AbilityInstance ability, float charge)
    {
        var definition = ability.Definition;
        return definition.CostMode == ChargeCostMode.Scaled
            ? definition.Cost * charge
            : definition.Cost;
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
        if (!IsEnabled || !CanUse(ability) || !PassesUseChecks(ability))
        {
            return AbilityFailureReason.Blocked;
        }

        if (!ability.IsReady)
        {
            return AbilityFailureReason.OnCooldown;
        }

        // A drained ability was paid for while it was held.
        cost =
            ability.Definition.CostMode == ChargeCostMode.Drained
                ? 0
                : GetCost(ability, ability.Charge);
        if (cost > 0 && !CanPayCost(ability, cost))
        {
            return AbilityFailureReason.CannotPay;
        }

        return null;
    }

    private bool PassesUseChecks(AbilityInstance ability)
    {
        // Invoking the event itself would only report its last subscriber's answer.
        foreach (var check in UseChecks?.GetInvocationList() ?? [])
        {
            if (!((Func<AbilityInstance, bool>)check)(ability))
            {
                return false;
            }
        }

        return true;
    }

    private bool TryActivate(AbilityInstance ability)
    {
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

    private bool ReleaseCharge(AbilityInstance ability)
    {
        if (!ability.IsCharging)
        {
            return false;
        }

        if (!ability.ChargeTracker.Release())
        {
            ability.ChargeTracker.Reset();
            EmitSignal(SignalName.ChargeCancelled, ability);
            return false;
        }

        var activated = TryActivate(ability);

        // Unless a handler started the next hold already.
        if (!ability.IsCharging)
        {
            ability.ChargeTracker.Reset();
        }

        return activated;
    }

    private bool CancelCharge(AbilityInstance ability)
    {
        if (!ability.IsCharging)
        {
            return false;
        }

        ability.ChargeTracker.Reset();
        EmitSignal(SignalName.ChargeCancelled, ability);
        return true;
    }

    private void ResetCooldown(AbilityInstance ability)
    {
        EmitRestored(ability, ability.Tracker.Reset());
    }

    private void AdvanceCharge(AbilityInstance ability, double delta)
    {
        var tracker = ability.ChargeTracker;
        var mode = ability.Definition.CostMode;
        var cost =
            mode == ChargeCostMode.Fixed
                ? 0
                : GetCost(ability, (float)tracker.ChargeAt(tracker.Time + delta));
        if (mode == ChargeCostMode.Drained)
        {
            cost *= (float)delta;
        }

        if (cost > 0 && !CanPayCost(ability, cost))
        {
            // A scaled charge stops growing at what can be paid for; a drained hold ends,
            // and one that never paid anything doesn't activate.
            if (mode == ChargeCostMode.Drained && tracker.Time > 0)
            {
                ReleaseCharge(ability);
            }
            else if (mode == ChargeCostMode.Drained)
            {
                CancelCharge(ability);
            }

            return;
        }

        if (cost > 0 && mode == ChargeCostMode.Drained)
        {
            PayCost(ability, cost);
        }

        tracker.Advance(delta);
    }

    private void EmitRestored(AbilityInstance ability, int restored)
    {
        // Before emitting: a handler may spend the charge again.
        var becameReady = restored > 0 && ability.Charges == restored;
        for (var i = 0; i < restored; i++)
        {
            EmitSignal(SignalName.ChargeRestored, ability);
        }

        if (becameReady)
        {
            EmitSignal(SignalName.AbilityReady, ability);
        }
    }
}
