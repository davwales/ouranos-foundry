#nullable enable

namespace Ouranos.Foundry.Features.Reputation.Types;

/// <summary>
/// One scope's standing moving from <paramref name="Previous"/> to <paramref name="Current"/>.
/// <paramref name="Source"/> is what was passed to <c>Change</c>; null for a pin, unpin or restore.
/// </summary>
public sealed record ReputationChange(string Scope, float Previous, float Current, object? Source);
