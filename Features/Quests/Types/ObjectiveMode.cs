#nullable enable

namespace Ouranos.Foundry.Features.Quests.Types;

/// <summary>
/// How an objective's progress moves towards its target.
/// </summary>
public enum ObjectiveMode
{
    /// <summary>
    /// Every amount is added: defeat 5 wolves, collect 20 herbs.
    /// </summary>
    Count,

    /// <summary>
    /// The progress is the highest amount seen: reach level 10, own 100 gold at once.
    /// </summary>
    Reach,
}
