#nullable enable

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// Something a pool reuses instead of creating anew, and which resets its own state as it
/// goes in and out. Both <c>NodePool</c> and <c>ObjectPool&lt;T&gt;</c> call these.
/// <para>
/// A reused instance keeps whatever it had when it was released, and a node's <c>_Ready</c>
/// runs only once: put per-use setup in <c>OnTakenFromPool</c>, not in <c>_Ready</c>.
/// </para>
/// </summary>
public interface IPoolable
{
    /// <summary>Called each time the pool hands the instance out, the first time included.</summary>
    void OnTakenFromPool();

    /// <summary>Called when the instance goes back. Stop timers, tweens and sounds here.</summary>
    void OnReturnedToPool();
}
