#nullable enable

using Godot;
using Ouranos.Foundry.Features.Reputation.Nodes;
using Ouranos.Foundry.Features.Reputation.Types;

namespace Ouranos.Foundry.Features.Reputation.Resources;

/// <summary>
/// A test of the standing with one scope, authored in the inspector: "at least 20 with the
/// guild", "below Neutral with this town". Anything can hold one and call
/// <see cref="IsMet"/> to gate dialogue, prices or aggression.
/// </summary>
[GlobalClass]
public partial class ReputationCondition : Resource
{
    [Export]
    public ReputationScopeDefinition? Scope { get; set; }

    [Export]
    public ReputationComparison Comparison { get; set; } = ReputationComparison.GreaterOrEqual;

    /// <summary>The standing to compare against. Ignored when <see cref="Tier"/> is set.</summary>
    [Export]
    public float Value { get; set; }

    /// <summary>
    /// When set, the scope's tier is compared against this one instead: at least Friendly,
    /// below Neutral, exactly Hostile.
    /// </summary>
    [Export]
    public ReputationTierDefinition? Tier { get; set; }

    /// <summary>Whether the condition holds. False, with an error, if it can't be evaluated.</summary>
    public virtual bool IsMet(ReputationManager? manager)
    {
        if (manager is null || Scope is null || !manager.HasScope(Scope.Id))
        {
            GD.PushError(
                $"ReputationCondition '{ResourcePath}': needs a manager and a Scope the manager has."
            );
            return false;
        }

        var standing = manager.GetStanding(Scope.Id);
        var target = Value;
        if (Tier is not null)
        {
            // Tiers are ordered by MinValue, so comparing those compares the tiers.
            standing = manager.GetTier(Scope.Id)?.MinValue ?? float.NaN;
            target = Tier.MinValue;
        }

        return Comparison switch
        {
            ReputationComparison.GreaterOrEqual => standing >= target,
            ReputationComparison.Greater => standing > target,
            ReputationComparison.LessOrEqual => standing <= target,
            ReputationComparison.Less => standing < target,
            _ => standing.Equals(target),
        };
    }
}
