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
    public AbilityInstance() { }

    internal AbilityInstance(AbilityDefinition definition)
    {
        Definition = definition;
        Tracker = new CooldownTracker(definition.Cooldown, definition.MaxCharges);
    }

    public AbilityDefinition Definition { get; } = new();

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

    internal CooldownTracker Tracker { get; } = new();
}
