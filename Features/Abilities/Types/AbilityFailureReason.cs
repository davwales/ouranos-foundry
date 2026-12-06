#nullable enable

namespace Ouranos.Foundry.Features.Abilities.Types;

/// <summary>
/// Why an <c>AbilityComponent</c> refused to activate an ability.
/// </summary>
public enum AbilityFailureReason
{
    /// <summary>The component is disabled, or its <c>CanUse</c> hook said no.</summary>
    Blocked,

    /// <summary>The ability has no charge left.</summary>
    OnCooldown,

    /// <summary>The cost can't be paid.</summary>
    CannotPay,
}
