#nullable enable

using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Features.Combat.Resources;
using Ouranos.Foundry.Features.Combat.Types;
using Ouranos.Foundry.Features.Combat.Utils;

namespace Ouranos.Foundry.Features.Combat.Nodes;

/// <summary>
/// Flies a <see cref="Hitbox2D"/> in a line (or an arc, with <see cref="Gravity"/>) from
/// <see cref="Launch"/> until it has hit <see cref="Pierce"/> hurtboxes, is blocked by a
/// physics body or runs out of range or lifetime. The path between two physics frames is
/// swept, so a fast projectile doesn't pass through a thin hurtbox or wall.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class Projectile2D : Node2D
{
    // A sweep handles one collider per step. Whatever is left after this many in a single
    // physics frame is moved through unchecked.
    private const int MaxSweepSteps = 16;

    /// <summary>
    /// Null: the first <see cref="Hitbox2D"/> child. Its first collision shape is the
    /// shape that is swept, and its collision mask selects the hurtboxes.
    /// </summary>
    [Export]
    public Hitbox2D? Hitbox { get; private set; }

    [Export]
    public float Speed { get; private set; } = 600f;

    /// <summary>
    /// The distance flown before it expires. 0: unlimited.
    /// </summary>
    [Export]
    public float MaxRange { get; private set; } = 1000f;

    /// <summary>
    /// The seconds of physics time flown before it expires. 0: unlimited.
    /// </summary>
    [Export]
    public double Lifetime { get; private set; }

    /// <summary>
    /// The number of hurtboxes it hits before it stops. 1: stops on the first hit.
    /// </summary>
    [Export(PropertyHint.Range, "1,100,1,or_greater")]
    public int Pierce { get; private set; } = 1;

    /// <summary>
    /// Acceleration applied to the velocity while flying. Zero: a straight line.
    /// </summary>
    [Export]
    public Vector2 Gravity { get; private set; }

    /// <summary>
    /// The physics bodies (walls, floors) that stop it. A character whose hurtbox it can hit
    /// doesn't.
    /// </summary>
    [Export(PropertyHint.Layers2DPhysics)]
    public uint WorldMask { get; private set; } = 1;

    /// <summary>
    /// Frees the projectile when it stops. Untick to reuse it: <see cref="Launch"/> again.
    /// </summary>
    [Export]
    public bool FreeOnStop { get; private set; } = true;

    /// <summary>
    /// The hitbox landed a hit. On the last one <see cref="IsFlying"/> is already false.
    /// </summary>
    [Signal]
    public delegate void HitEventHandler(HitData hit);

    /// <summary>
    /// A physics body on <see cref="WorldMask"/> stopped it, at its current position.
    /// </summary>
    [Signal]
    public delegate void BlockedEventHandler(Node collider);

    /// <summary>
    /// It ran out of range or lifetime.
    /// </summary>
    [Signal]
    public delegate void ExpiredEventHandler();

    private readonly ProjectileFlight _flight = new();
    private readonly PhysicsShapeQueryParameters2D _query = new() { CollideWithAreas = true };
    private CollisionShape2D? _shape;

    public bool IsFlying => _flight.IsFlying;

    public Vector2 Velocity { get; private set; }

    public override void _EnterTree()
    {
        Hitbox ??= GetChildren().OfType<Hitbox2D>().FirstOrDefault();
        Hitbox?.HitLanded += OnHitLanded;
    }

    public override void _ExitTree()
    {
        if (Hitbox is not null && IsInstanceValid(Hitbox))
        {
            Hitbox.HitLanded -= OnHitLanded;
        }
    }

    public override void _Ready()
    {
        // Nothing is hit until Launch.
        if (!IsFlying)
        {
            Hitbox?.Deactivate();
        }

        SetPhysicsProcess(IsFlying);
    }

    public override void _PhysicsProcess(double delta)
    {
        Velocity += Gravity * (float)delta;

        var speed = Velocity.Length();
        var distance = (float)Mathf.Min(speed * delta, _flight.RemainingRange);
        if (speed > 0)
        {
            Face(Velocity);
            Sweep(Velocity / speed * distance);
        }

        // False when the sweep ended in the last hit or a wall.
        if (_flight.Advance(distance, delta))
        {
            Stop();
            EmitSignal(SignalName.Expired);
        }
    }

    /// <summary>
    /// Starts a fresh flight from <paramref name="origin"/> (global) along
    /// <paramref name="direction"/>, forgetting everything about the previous one. The
    /// hits are credited to <paramref name="source"/>, who is neither hit nor in the way,
    /// and spare <paramref name="team"/>. The projectile must be in the tree.
    /// </summary>
    public void Launch(
        Vector2 origin,
        Vector2 direction,
        Node? source = null,
        StringName? team = null
    )
    {
        _shape = Hitbox?.GetChildren().OfType<CollisionShape2D>().FirstOrDefault();
        if (!IsInsideTree() || Hitbox is null || _shape?.Shape is null)
        {
            GD.PushError(
                $"{nameof(Projectile2D)} '{Name}': Launch needs the projectile in the tree and a {nameof(Hitbox2D)} with a collision shape."
            );
            return;
        }

        GlobalPosition = origin;
        Velocity = direction.Normalized() * Speed;
        Face(Velocity);
        Hitbox.SetSource(source);
        Hitbox.SetTeam(team ?? "");
        Hitbox.Activate();
        _flight.Launch(MaxRange, Lifetime, Pierce);
        SetPhysicsProcess(true);
    }

    /// <summary>
    /// Moves along <paramref name="motion"/>, dealing with everything in the way in the
    /// order it is reached. Stops short at the last hit or at a wall.
    /// </summary>
    private void Sweep(Vector2 motion)
    {
        if (Hitbox is null || _shape is null)
        {
            return;
        }

        var space = GetWorld2D().DirectSpaceState;
        _query.Shape = _shape.Shape;
        _query.CollisionMask = Hitbox.CollisionMask | WorldMask;
        var exclude = new Godot.Collections.Array<Rid> { Hitbox.GetRid() };

        for (var step = 0; step < MaxSweepSteps; step++)
        {
            _query.Exclude = exclude;
            _query.Transform = _shape.GlobalTransform;
            _query.Motion = Vector2.Zero;
            ResolveOverlaps(space, exclude);
            if (!IsFlying)
            {
                return;
            }

            _query.Motion = motion;
            var reached = space.CastMotion(_query)[1];
            if (reached >= 1f)
            {
                break;
            }

            GlobalPosition += motion * reached;
            motion *= 1f - reached;
        }

        GlobalPosition += motion;
    }

    /// <summary>
    /// Deals with everything the shape overlaps where it is, hurtboxes before walls, and
    /// leaves it out of the rest of the sweep. A cast skips whatever the shape overlaps or
    /// touches at its start, so this runs before each one: it is what catches a wall the
    /// projectile was launched inside, or one its last step ended flush against.
    /// </summary>
    private void ResolveOverlaps(
        PhysicsDirectSpaceState2D space,
        Godot.Collections.Array<Rid> exclude
    )
    {
        if (Hitbox is null)
        {
            return;
        }

        Node? wall = null;
        foreach (var result in space.IntersectShape(_query))
        {
            exclude.Add(result["rid"].AsRid());
            var collider = result["collider"].AsGodotObject();

            if (collider is Hurtbox2D hurtbox)
            {
                if (IsOnHitboxMask(hurtbox))
                {
                    Hitbox.TryHit(hurtbox);
                }

                if (!IsFlying)
                {
                    return;
                }
            }
            else if (collider is Node body and not Area2D && IsWall(body))
            {
                wall ??= body;
            }
        }

        // A handler of the hits above may have freed it.
        if (IsInstanceValid(wall))
        {
            Stop();
            EmitSignal(SignalName.Blocked, wall);
        }
    }

    private bool IsWall(Node body)
    {
        // A tile map has no layer of its own: the query's mask already filtered its bodies.
        var onWorldMask =
            body is not CollisionObject2D collisionObject
            || (collisionObject.CollisionLayer & WorldMask) != 0;
        return onWorldMask
            && !HitRules.IsUnderSource(Hitbox?.Source, body)
            && !IsHitOnItsHurtbox(body);
    }

    // A character whose hurtbox is in reach is hit there: its body, which may be larger, isn't
    // in the way.
    private bool IsHitOnItsHurtbox(Node body)
    {
        return body is CharacterBody2D
            && body.FindChildren("*", nameof(Area2D), owned: false)
                .OfType<Hurtbox2D>()
                .Any(IsOnHitboxMask);
    }

    private bool IsOnHitboxMask(Hurtbox2D hurtbox)
    {
        return Hitbox is not null && (hurtbox.CollisionLayer & Hitbox.CollisionMask) != 0;
    }

    private void OnHitLanded(HitData hit)
    {
        if (_flight.RecordHit())
        {
            Stop();
        }

        EmitSignal(SignalName.Hit, hit);
    }

    private void Face(Vector2 direction)
    {
        if (!direction.IsZeroApprox())
        {
            GlobalRotation = direction.Angle();
        }
    }

    private void Stop()
    {
        _flight.Stop();
        Hitbox?.Deactivate();
        SetPhysicsProcess(false);

        if (FreeOnStop)
        {
            NodePool.Recycle(this);
        }
    }
}
