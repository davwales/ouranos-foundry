#nullable enable

using System;

namespace Ouranos.Foundry.Features.Abilities.Types;

/// <summary>
/// Charges that recharge one at a time: the logic behind the <c>Cooldown</c> node and
/// every <c>AbilityInstance</c>. It starts full, and time only passes in
/// <see cref="Advance"/>.
/// </summary>
public sealed class CooldownTracker
{
    public CooldownTracker(double duration = 0, int maxCharges = 1)
    {
        Duration = duration;
        MaxCharges = maxCharges;
    }

    /// <summary>
    /// Time to restore one charge. A change applies to recharges that start afterwards;
    /// the one in progress keeps its length. With 0 there is no cooldown: consuming
    /// doesn't use up a charge.
    /// </summary>
    public double Duration
    {
        get;
        set => field = Math.Max(value, 0);
    }

    /// <summary>
    /// At least 1. Raising it keeps a full tracker full, and otherwise adds empty charges
    /// that recharge in turn. Lowering it drops the charges above the new maximum.
    /// </summary>
    public int MaxCharges
    {
        get;
        set
        {
            var wasFull = !IsRecharging;
            field = Math.Max(value, 1);
            if (wasFull || Charges >= field)
            {
                Refill();
            }
        }
    } = 1;

    public int Charges { get; private set; } = 1;

    /// <summary>
    /// Time until the next charge is restored. 0 when full.
    /// </summary>
    public double Remaining { get; private set; }

    /// <summary>
    /// Length of the recharge in progress. 0 when full.
    /// </summary>
    public double RechargeDuration { get; private set; }

    public bool IsReady => Charges > 0;

    public bool IsRecharging => Charges < MaxCharges;

    /// <summary>
    /// 0..1 towards the next charge. 1 when full.
    /// </summary>
    public double Progress => IsRecharging ? Math.Clamp(1 - Remaining / RechargeDuration, 0, 1) : 1;

    /// <summary>
    /// Uses one charge and, unless a recharge is already running, starts one. Returns
    /// false if there is no charge.
    /// </summary>
    public bool TryConsume()
    {
        if (Charges == 0)
        {
            return false;
        }

        if (Duration <= 0)
        {
            return true;
        }

        if (!IsRecharging)
        {
            RechargeDuration = Duration;
            Remaining = Duration;
        }

        Charges--;
        return true;
    }

    /// <summary>
    /// Counts the recharge down and returns how many charges it restored. Time left over
    /// after a charge carries into the next recharge, so a large delta can restore several.
    /// </summary>
    public int Advance(double delta)
    {
        if (delta <= 0 || !IsRecharging)
        {
            return 0;
        }

        var before = Charges;
        Remaining -= delta;
        while (IsRecharging && Remaining <= 0)
        {
            Charges++;
            if (Duration <= 0)
            {
                Charges = MaxCharges;
            }
            else if (IsRecharging)
            {
                RechargeDuration = Duration;
                Remaining += Duration;
            }
        }

        if (!IsRecharging)
        {
            Refill();
        }

        return Charges - before;
    }

    /// <summary>
    /// Restores every charge at once and returns how many that was.
    /// </summary>
    public int Reset()
    {
        var restored = MaxCharges - Charges;
        Refill();
        return restored;
    }

    private void Refill()
    {
        Charges = MaxCharges;
        Remaining = 0;
        RechargeDuration = 0;
    }
}
