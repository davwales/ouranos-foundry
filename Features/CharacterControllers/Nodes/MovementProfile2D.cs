#nullable enable

using Godot;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// One way of moving a <see cref="CharacterController2D"/>. The controller runs a single
/// profile at a time and calls <see cref="Move"/> on it every physics tick. Subclass it
/// for a custom movement style.
/// </summary>
[GlobalClass]
public abstract partial class MovementProfile2D : Node
{
    /// <summary>
    /// Multiplies forces passed to <see cref="CharacterController2D.ApplyExternalForce"/>.
    /// Zero makes the body ignore them.
    /// </summary>
    public virtual float ExternalForceScale => 1f;

    /// <summary>
    /// The profile became the active one. The body keeps the velocity it had.
    /// </summary>
    public virtual void Enter(CharacterController2D body) { }

    public virtual void Exit(CharacterController2D body) { }

    /// <summary>
    /// Runs one physics tick. The profile moves the body itself, with
    /// <c>MoveAndSlide</c> or by setting its position.
    /// </summary>
    public abstract void Move(CharacterController2D body, MovementInput input, double delta);

    /// <summary>
    /// Whether the body counts as having reached a <see cref="CharacterController2D.MoveTo"/>
    /// target. By default, being within <see cref="CharacterController2D.ArrivalDistance"/>.
    /// </summary>
    public virtual bool HasArrived(CharacterController2D body, Vector2 target)
    {
        return body.GlobalPosition.DistanceTo(target) <= body.ArrivalDistance;
    }

    /// <summary>
    /// The direction to steer in: the input direction if there is one, otherwise a unit
    /// vector toward the target, or zero once the body has arrived.
    /// </summary>
    protected Vector2 ResolveDirection(CharacterController2D body, MovementInput input)
    {
        if (input.Direction != Vector2.Zero || input.Target is not { } target)
        {
            return input.Direction;
        }

        return HasArrived(body, target) ? Vector2.Zero : body.GlobalPosition.DirectionTo(target);
    }
}
