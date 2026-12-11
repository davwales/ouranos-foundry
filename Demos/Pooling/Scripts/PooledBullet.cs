using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Demos.Pooling;

/// <summary>
/// A bullet that knows nothing about its pool: it resets itself in the <see cref="IPoolable"/>
/// hooks and calls <c>NodePool.Recycle</c> where an unpooled bullet would call
/// <c>QueueFree</c>.
/// </summary>
public partial class PooledBullet : Node2D, IPoolable
{
    [Export]
    public float Radius { get; private set; } = 5f;

    private Vector2 _velocity;

    public void Launch(Vector2 position, Vector2 velocity, Color color)
    {
        Position = position;
        _velocity = velocity;
        Modulate = color;
    }

    public void OnTakenFromPool()
    {
        // A reused bullet still has the scale it shrank to last time.
        Scale = Vector2.One;
    }

    public void OnReturnedToPool() { }

    public override void _Process(double delta)
    {
        Position += _velocity * (float)delta;
        Scale = Scale.MoveToward(new Vector2(0.4f, 0.4f), (float)delta * 0.25f);

        if (!GetViewportRect().Grow(Radius).HasPoint(Position))
        {
            NodePool.Recycle(this);
        }
    }

    public override void _Draw()
    {
        DrawCircle(Vector2.Zero, Radius, Colors.White);
    }
}
