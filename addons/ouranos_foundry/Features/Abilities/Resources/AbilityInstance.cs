#nullable enable

using Godot;
using Ouranos.Foundry.Features.Abilities.Nodes;
using Ouranos.Foundry.Features.Abilities.Types;

namespace Ouranos.Foundry.Features.Abilities.Resources;

/// <summary>
/// One ability held by an <see cref="AbilityComponent"/>, with its charges and cooldown.
/// The component creates and updates it; read it from signals or <c>GetAbility</c>. Use
/// <c>SetMeta</c> to keep per-owner state.
/// </summary>
[GlobalClass]
public partial class AbilityInstance : Resource
{
    public AbilityInstance()
        : this(new AbilityDefinition()) { }

    internal AbilityInstance(AbilityDefinition definition)
    {
        Definition = definition;
        Tracker = new CooldownTracker(definition.Cooldown, definition.MaxCharges);
    }

    public AbilityDefinition Definition { get; }

    public StringName Id => Definition.Id;

    public int Charges => Tracker.Charges;

    public int MaxCharges => Tracker.MaxCharges;

    /// <summary>
    /// Time until the next charge is restored. 0 when every charge is available.
    /// </summary>
    public double CooldownRemaining => Tracker.Remaining;

    /// <summary>
    /// Length of the recharge in progress, as <c>GetCooldown</c> returned it when the
    /// recharge started. 0 when every charge is available.
    /// </summary>
    public double CooldownDuration => Tracker.RechargeDuration;

    /// <summary>
    /// 0..1 towards the next charge. 1 when every charge is available.
    /// </summary>
    public double CooldownProgress => Tracker.Progress;

    /// <summary>
    /// True while there is a charge to spend. The component may still refuse to activate
    /// it: see <c>AbilityComponent.CanActivate</c>.
    /// </summary>
    public bool IsReady => Tracker.IsReady;

    /// <summary>
    /// True while the ability is held, between <c>BeginCharge</c> and its release.
    /// </summary>
    public bool IsCharging => ChargeTracker.IsCharging;

    /// <summary>
    /// How long the ability has been held, up to its <c>MaxChargeTime</c>. Still set while
    /// <c>OnActivated</c> and <c>AbilityActivated</c> run, and 0 afterwards.
    /// </summary>
    public double ChargeTime => ChargeTracker.Time;

    /// <summary>
    /// 0..1: <see cref="ChargeTime"/> as a share of the definition's <c>MaxChargeTime</c>.
    /// Always 1 for an ability without one.
    /// </summary>
    public float Charge => (float)ChargeTracker.Charge;

    internal CooldownTracker Tracker { get; }

    internal ChargeTracker ChargeTracker { get; } = new();
}
