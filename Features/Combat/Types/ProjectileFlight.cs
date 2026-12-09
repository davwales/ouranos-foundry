#nullable enable

using System;

namespace Ouranos.Foundry.Features.Combat.Types;

/// <summary>
/// The bookkeeping behind a projectile: whether it is flying, how far it may still go and
/// how many hits it has left. Distance and time only move through <see cref="Advance"/>.
/// </summary>
public sealed class ProjectileFlight
{
    private double _rangeLeft;
    private double _timeLeft;
    private int _hitsLeft;

    public bool IsFlying { get; private set; }

    /// <summary>
    /// How far the projectile may still travel. Infinite without a range limit.
    /// </summary>
    public double RemainingRange => IsFlying ? _rangeLeft : 0;

    /// <summary>
    /// Starts a fresh flight. <paramref name="maxRange"/> and <paramref name="lifetime"/>
    /// &lt;= 0 are unlimited. The flight ends on hit number <paramref name="pierce"/>
    /// (at least 1).
    /// </summary>
    public void Launch(double maxRange, double lifetime, int pierce)
    {
        _rangeLeft = maxRange > 0 ? maxRange : double.PositiveInfinity;
        _timeLeft = lifetime > 0 ? lifetime : double.PositiveInfinity;
        _hitsLeft = Math.Max(pierce, 1);
        IsFlying = true;
    }

    public void Stop()
    {
        IsFlying = false;
    }

    /// <summary>
    /// Returns true when this hit used up the pierce count and ended the flight.
    /// </summary>
    public bool RecordHit()
    {
        if (!IsFlying)
        {
            return false;
        }

        _hitsLeft--;
        IsFlying = _hitsLeft > 0;
        return !IsFlying;
    }

    /// <summary>
    /// Returns true when this call ran the range or the lifetime out and ended the flight.
    /// </summary>
    public bool Advance(double distance, double delta)
    {
        if (!IsFlying)
        {
            return false;
        }

        _rangeLeft -= distance;
        _timeLeft -= delta;
        IsFlying = _rangeLeft > 0 && _timeLeft > 0;
        return !IsFlying;
    }
}
