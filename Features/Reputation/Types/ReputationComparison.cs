#nullable enable

namespace Ouranos.Foundry.Features.Reputation.Types;

/// <summary>How a <c>ReputationCondition</c> compares a scope's standing to its target.</summary>
public enum ReputationComparison
{
    GreaterOrEqual,
    Greater,
    LessOrEqual,
    Less,
    Equal,
}
