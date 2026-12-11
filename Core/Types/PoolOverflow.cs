#nullable enable

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// What a <c>NodePool</c> does when every one of its <c>MaxSize</c> nodes is in use and
/// another is asked for.
/// </summary>
public enum PoolOverflow
{
    /// <summary>Create one more. It is freed, not kept, when it comes back.</summary>
    Grow,

    /// <summary>Take back the node that has been out the longest and hand it out again.</summary>
    ReuseOldest,

    /// <summary>Hand out nothing: <c>Get</c> returns null.</summary>
    Refuse,
}
