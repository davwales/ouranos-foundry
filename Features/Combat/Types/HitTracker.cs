#nullable enable

using System.Collections.Generic;

namespace Ouranos.Foundry.Features.Combat.Types;

/// <summary>
/// The bookkeeping behind a hitbox: whether it is active, for how much longer, and which
/// targets it may not hit yet. Time only moves through <see cref="Advance"/>.
/// </summary>
public sealed class HitTracker<T>
    where T : notnull
{
    // Target -> the time on _clock at which it can be hit again.
    private readonly Dictionary<T, double> _blockedUntil = [];
    private double _clock;
    private double _deactivateAt;

    public bool IsActive { get; private set; }

    /// <summary>
    /// Starts a fresh activation that has hit nobody. <paramref name="duration"/> &lt;= 0
    /// lasts until <see cref="Deactivate"/>.
    /// </summary>
    public void Activate(double duration = 0)
    {
        _blockedUntil.Clear();
        _clock = 0;
        _deactivateAt = duration > 0 ? duration : double.PositiveInfinity;
        IsActive = true;
    }

    public void Deactivate()
    {
        IsActive = false;
    }

    public bool CanHit(T target)
    {
        return IsActive && !_blockedUntil.ContainsKey(target);
    }

    /// <summary>
    /// Blocks <paramref name="target"/> for <paramref name="rehitInterval"/>, or for the
    /// rest of the activation when it is &lt;= 0.
    /// </summary>
    public void Record(T target, double rehitInterval = 0)
    {
        _blockedUntil[target] =
            rehitInterval > 0 ? _clock + rehitInterval : double.PositiveInfinity;
    }

    /// <summary>
    /// Returns true when this call ran the activation's duration out.
    /// </summary>
    public bool Advance(double delta)
    {
        if (!IsActive)
        {
            return false;
        }

        _clock += delta;

        foreach (var (target, time) in _blockedUntil)
        {
            if (time <= _clock)
            {
                _blockedUntil.Remove(target);
            }
        }

        if (_clock < _deactivateAt)
        {
            return false;
        }

        IsActive = false;
        return true;
    }
}
