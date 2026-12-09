#nullable enable

using System;

namespace Ouranos.Foundry.Features.Abilities.Types;

/// <summary>
/// A hold that builds up until it's released: the logic behind a charged
/// <c>AbilityInstance</c>. Time only passes in <see cref="Advance"/>.
/// </summary>
public sealed class ChargeTracker
{
    public ChargeTracker(double minTime = 0, double maxTime = 0)
    {
        MinTime = minTime;
        MaxTime = maxTime;
    }

    /// <summary>
    /// A hold released before this is too short to count: see <see cref="Release"/>.
    /// </summary>
    public double MinTime
    {
        get;
        set => field = Math.Max(value, 0);
    }

    /// <summary>
    /// The hold time at which the charge is full, and where <see cref="Time"/> stops. With
    /// 0 the hold has no limit and the charge is always full.
    /// </summary>
    public double MaxTime
    {
        get;
        set => field = Math.Max(value, 0);
    }

    public bool IsCharging { get; private set; }

    /// <summary>
    /// How long the hold has lasted. Kept after <see cref="Release"/>, until
    /// <see cref="Reset"/> or the next <see cref="Begin"/>.
    /// </summary>
    public double Time { get; private set; }

    /// <summary>
    /// 0..1: <see cref="Time"/> as a share of <see cref="MaxTime"/>.
    /// </summary>
    public double Charge => ChargeAt(Time);

    /// <summary>
    /// What <see cref="Charge"/> would be after holding for <paramref name="time"/>.
    /// </summary>
    public double ChargeAt(double time)
    {
        return MaxTime > 0 ? Math.Clamp(time / MaxTime, 0, 1) : 1;
    }

    /// <summary>
    /// Starts a hold from zero. Returns false if one is already running.
    /// </summary>
    public bool Begin()
    {
        if (IsCharging)
        {
            return false;
        }

        IsCharging = true;
        Time = 0;
        return true;
    }

    /// <summary>
    /// Adds to the hold, up to <see cref="MaxTime"/>. Does nothing unless charging.
    /// </summary>
    public void Advance(double delta)
    {
        if (!IsCharging || delta <= 0)
        {
            return;
        }

        Time += delta;
        if (MaxTime > 0)
        {
            Time = Math.Min(Time, MaxTime);
        }
    }

    /// <summary>
    /// Ends the hold, keeping <see cref="Time"/> and <see cref="Charge"/> readable. Returns
    /// whether a hold was running and had lasted at least <see cref="MinTime"/>.
    /// </summary>
    public bool Release()
    {
        var wasCharging = IsCharging;
        IsCharging = false;
        return wasCharging && Time >= MinTime;
    }

    /// <summary>
    /// Ends the hold, if any, and clears <see cref="Time"/>.
    /// </summary>
    public void Reset()
    {
        IsCharging = false;
        Time = 0;
    }
}
