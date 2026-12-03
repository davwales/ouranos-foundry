#nullable enable

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// A registered debug command, for help listings. <c>Usage</c> reads like
/// <c>give &lt;item&gt; [count]</c>.
/// </summary>
public sealed record DebugCommandInfo(string Name, string Description, string Usage);
