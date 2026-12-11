using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Tests.Core.Nodes;

/// <summary>
/// Counts its pool hooks.
/// </summary>
public partial class PoolableProbe : Node2D, IPoolable
{
    public int TakenCount { get; private set; }

    public int ReturnedCount { get; private set; }

    public void OnTakenFromPool()
    {
        TakenCount++;
    }

    public void OnReturnedToPool()
    {
        ReturnedCount++;
    }
}
