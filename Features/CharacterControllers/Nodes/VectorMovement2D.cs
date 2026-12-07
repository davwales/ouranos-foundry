#nullable enable

using Godot;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// Direction × speed, with optional smoothing: the classic top-down movement.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class VectorMovement2D : MovementProfile2D
{
    [Export]
    public float Speed { get; private set; } = 200f;

    /// <summary>
    /// How fast the body speeds up, in px/s². 0 reaches full speed instantly.
    /// </summary>
    [Export]
    public float Acceleration { get; private set; }

    /// <summary>
    /// How fast the body stops without input, in px/s². 0 stops instantly.
    /// </summary>
    [Export]
    public float Deceleration { get; private set; }

    public override void Enter(CharacterController2D body)
    {
        body.MotionMode = CharacterBody2D.MotionModeEnum.Floating;
    }

    public override void Move(CharacterController2D body, MovementInput input, double delta)
    {
        var step = (float)delta;
        var desired = ResolveDirection(body, input) * Speed;
        if (input.Direction == Vector2.Zero && input.Target is { } target && step > 0)
        {
            // Slow down for the last step rather than overshooting the target.
            desired = desired.LimitLength(body.GlobalPosition.DistanceTo(target) / step);
        }

        var rate = desired == Vector2.Zero ? Deceleration : Acceleration;
        body.Velocity = rate > 0 ? body.Velocity.MoveToward(desired, rate * step) : desired;
        body.MoveAndSlide();
    }
}
