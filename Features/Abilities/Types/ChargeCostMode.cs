#nullable enable

namespace Ouranos.Foundry.Features.Abilities.Types;

/// <summary>
/// How an ability's <c>Cost</c> is paid when it's held and released.
/// </summary>
public enum ChargeCostMode
{
    /// <summary>The full cost when it activates, whatever the charge.</summary>
    Fixed,

    /// <summary>The cost times the 0..1 charge when it activates.</summary>
    Scaled,

    /// <summary>
    /// The cost per second while it's held, and nothing when it activates. It's released
    /// automatically once the cost can no longer be paid.
    /// </summary>
    Drained,
}
