#nullable enable

using Godot;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// Thrust, mass and friction: input pushes the body, and it keeps its momentum. For
/// ships, ice, hovercraft or anything that drifts.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class KineticMovement2D : MovementProfile2D
{
    /// <summary>
    /// The force full input applies. Acceleration is <c>Thrust / Mass</c>, in px/s².
    /// </summary>
    [Export]
    public float Thrust { get; private set; } = 600f;

    [Export]
    public float Mass { get; private set; } = 1f;

    /// <summary>
    /// The fraction of velocity lost per second, applied independently of the frame
    /// rate. 0 never slows down.
    /// </summary>
    [Export]
    public float Friction { get; private set; } = 2f;

    /// <summary>
    /// 0 means unlimited.
    /// </summary>
    [Export]
    public float MaxSpeed { get; private set; } = 400f;

    public override float ExternalForceScale => 1f / SafeMass;

    private float SafeMass => Mathf.Max(Mass, 0.001f);

    public override void Enter(CharacterController2D body)
    {
        body.MotionMode = CharacterBody2D.MotionModeEnum.Floating;
    }

    public override void Move(CharacterController2D body, MovementInput input, double delta)
    {
        var step = (float)delta;
        var velocity = body.Velocity + ResolveDirection(body, input) * (Thrust / SafeMass) * step;
        velocity *= Mathf.Exp(-Mathf.Max(Friction, 0f) * step);
        if (MaxSpeed > 0)
        {
            velocity = velocity.LimitLength(MaxSpeed);
        }

        body.Velocity = velocity;
        body.MoveAndSlide();

        // A floating body keeps its velocity when it hits a wall nearly head-on, which
        // would leave it pressing against the wall until thrust had cancelled it.
        if (body.IsOnWall() && body.Velocity.Dot(body.GetWallNormal()) < 0)
        {
            body.Velocity = body.Velocity.Slide(body.GetWallNormal());
        }
    }
}
