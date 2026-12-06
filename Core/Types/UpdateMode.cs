#nullable enable

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// What advances a time-driven node's timers (e.g. <c>StatusEffectComponent</c>).
/// </summary>
public enum UpdateMode
{
    /// <summary>Every frame, by <c>_Process</c> delta (seconds).</summary>
    Process,

    /// <summary>Every physics tick, by <c>_PhysicsProcess</c> delta (seconds).</summary>
    Physics,

    /// <summary>
    /// Only when you call <c>Advance</c>. Durations are in whatever unit you advance by,
    /// e.g. <c>Advance(1)</c> once per turn.
    /// </summary>
    Manual,
}
