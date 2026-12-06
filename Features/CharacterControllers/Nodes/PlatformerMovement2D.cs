#nullable enable

using Godot;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// Side-view run and jump with gravity, variable jump height, coyote time, jump
/// buffering and air jumps.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class PlatformerMovement2D : MovementProfile2D
{
    [Export]
    public float Speed { get; private set; } = 200f;

    /// <summary>
    /// In px/s². 0 reaches full speed instantly.
    /// </summary>
    [Export]
    public float Acceleration { get; private set; } = 1600f;

    /// <summary>
    /// In px/s². 0 stops instantly.
    /// </summary>
    [Export]
    public float Deceleration { get; private set; } = 2000f;

    /// <summary>
    /// Multiplies <see cref="Acceleration"/> and <see cref="Deceleration"/> in the air.
    /// </summary>
    [Export]
    public float AirControl { get; private set; } = 0.6f;

    /// <summary>
    /// How high a full jump rises, in pixels.
    /// </summary>
    [Export]
    public float JumpHeight { get; private set; } = 72f;

    /// <summary>
    /// In px/s². 0 uses the project's default 2D gravity.
    /// </summary>
    [Export]
    public float Gravity { get; private set; }

    /// <summary>
    /// Multiplies gravity while falling.
    /// </summary>
    [Export]
    public float FallGravityScale { get; private set; } = 1.5f;

    [Export]
    public float MaxFallSpeed { get; private set; } = 900f;

    /// <summary>
    /// Releasing jump while rising multiplies the upward velocity by this, so a tap is a
    /// short hop. 1 always jumps the full height.
    /// </summary>
    [Export]
    public float JumpCutoff { get; private set; } = 0.5f;

    /// <summary>
    /// Seconds after walking off a ledge during which a jump still counts as grounded.
    /// </summary>
    [Export]
    public double CoyoteTime { get; private set; } = 0.1;

    /// <summary>
    /// Seconds a jump press is remembered, so pressing just before landing still jumps.
    /// </summary>
    [Export]
    public double JumpBufferTime { get; private set; } = 0.1;

    /// <summary>
    /// Extra jumps in mid-air. 1 is a double jump.
    /// </summary>
    [Export]
    public int AirJumps { get; private set; }

    [Signal]
    public delegate void JumpedEventHandler(bool inAir);

    [Signal]
    public delegate void LandedEventHandler();

    private CharacterController2D? _body;
    private double _coyoteLeft;
    private double _bufferLeft;
    private bool _wasJumpHeld;

    // Rising from a jump that releasing the input can still cut short.
    private bool _canCutJump;

    // False until the first tick has found out whether the body starts on the floor.
    private bool _settled;

    public bool IsGrounded { get; private set; }

    public int AirJumpsLeft { get; private set; }

    /// <summary>
    /// Whether a jump press would jump now: grounded, within coyote time, or with air jumps left.
    /// </summary>
    public bool CanJump => HasFooting || AirJumpsLeft > 0;

    private bool HasFooting => IsGrounded || _coyoteLeft > 0;

    private float EffectiveGravity =>
        Gravity > 0
            ? Gravity
            : ProjectSettings.GetSetting("physics/2d/default_gravity", 980f).AsSingle();

    public override void Enter(CharacterController2D body)
    {
        _body = body;
        body.MotionMode = CharacterBody2D.MotionModeEnum.Grounded;
        body.UpDirection = Vector2.Up;
        IsGrounded = false;
        AirJumpsLeft = AirJumps;
        _coyoteLeft = 0;
        _bufferLeft = 0;
        _wasJumpHeld = false;
        _canCutJump = false;
        _settled = false;
    }

    public override void Exit(CharacterController2D body)
    {
        _body = null;
    }

    public override void Move(CharacterController2D body, MovementInput input, double delta)
    {
        var step = (float)delta;

        _coyoteLeft = IsGrounded ? CoyoteTime : _coyoteLeft - delta;
        _bufferLeft = input.JumpPressed ? JumpBufferTime : _bufferLeft - delta;
        if ((input.JumpPressed || _bufferLeft > 0) && CanJump)
        {
            if (!HasFooting)
            {
                AirJumpsLeft--;
            }

            Jump();
        }

        var velocity = body.Velocity;

        var run = Steer(body, input) * Speed;
        var rate = (run == 0 ? Deceleration : Acceleration) * (IsGrounded ? 1f : AirControl);
        velocity.X = rate > 0 ? Mathf.MoveToward(velocity.X, run, rate * step) : run;

        if (!IsGrounded)
        {
            var gravity = EffectiveGravity * (velocity.Y > 0 ? FallGravityScale : 1f);
            velocity.Y = Mathf.Min(velocity.Y + gravity * step, MaxFallSpeed);
        }

        if (velocity.Y >= 0)
        {
            _canCutJump = false;
        }
        else if (_canCutJump && _wasJumpHeld && !input.JumpHeld)
        {
            velocity.Y *= JumpCutoff;
            _canCutJump = false;
        }

        _wasJumpHeld = input.JumpHeld;

        body.Velocity = velocity;
        body.MoveAndSlide();

        var grounded = body.IsOnFloor();
        if (grounded && !IsGrounded)
        {
            AirJumpsLeft = AirJumps;
            if (_settled)
            {
                EmitSignal(SignalName.Landed);
            }
        }

        IsGrounded = grounded;
        _settled = true;
    }

    /// <summary>
    /// Targets only steer horizontally, so arriving means being level with the target.
    /// </summary>
    public override bool HasArrived(CharacterController2D body, Vector2 target)
    {
        return Mathf.Abs(target.X - body.GlobalPosition.X) <= body.ArrivalDistance;
    }

    /// <summary>
    /// Jumps now, whatever the state, to <see cref="JumpHeight"/> × <paramref name="strength"/>.
    /// It doesn't use up an air jump, so a game can apply its own jump rules.
    /// </summary>
    public void Jump(float strength = 1f)
    {
        if (_body is null)
        {
            return;
        }

        var inAir = !HasFooting;
        var height = JumpHeight * Mathf.Max(strength, 0f);
        _body.Velocity = _body.Velocity with { Y = -Mathf.Sqrt(2f * EffectiveGravity * height) };

        IsGrounded = false;
        _coyoteLeft = 0;
        _bufferLeft = 0;
        _canCutJump = true;
        EmitSignal(SignalName.Jumped, inAir);
    }

    private float Steer(CharacterController2D body, MovementInput input)
    {
        if (input.Direction != Vector2.Zero || input.Target is not { } target)
        {
            return input.Direction.X;
        }

        return HasArrived(body, target) ? 0f : Mathf.Sign(target.X - body.GlobalPosition.X);
    }
}
