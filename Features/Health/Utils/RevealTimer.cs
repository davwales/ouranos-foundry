#nullable enable

using System;

namespace Ouranos.Foundry.Features.Health.Utils;

/// <summary>
/// The timing of a bar that appears when something happens, stays for a while and fades
/// out. Shared by the 2D and 3D floating bars. It counts the deltas it is given, so it
/// pauses with the node that advances it.
/// </summary>
public sealed class RevealTimer
{
    private double _fadeDuration;
    private double _timeLeft;

    /// <summary>False once the fade has finished, and before the first <c>Start</c>.</summary>
    public bool IsRunning => _timeLeft > 0;

    /// <summary>1 while shown, falling to 0 over the fade.</summary>
    public float Alpha =>
        _fadeDuration > 0 ? (float)Math.Clamp(_timeLeft / _fadeDuration, 0, 1)
        : IsRunning ? 1f
        : 0f;

    /// <summary>
    /// Shows for <paramref name="displayDuration"/>, then fades for
    /// <paramref name="fadeDuration"/>.
    /// </summary>
    public void Start(double displayDuration, double fadeDuration)
    {
        _fadeDuration = Math.Max(fadeDuration, 0);
        _timeLeft = Math.Max(displayDuration, 0) + _fadeDuration;
    }

    public void Stop()
    {
        _timeLeft = 0;
    }

    /// <summary>Counts down and returns the new <c>Alpha</c>.</summary>
    public float Advance(double delta)
    {
        _timeLeft = Math.Max(_timeLeft - delta, 0);
        return Alpha;
    }
}
