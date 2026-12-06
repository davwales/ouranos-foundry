#nullable enable

using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// A character body moved by one of its swappable <see cref="MovementProfile2D"/>
/// children. Each physics tick it gathers what the character wants to do, from its
/// <see cref="InputHandlerComponent"/> and from code (<see cref="SetMoveDirection"/>,
/// <see cref="MoveTo"/>, <see cref="Jump"/>), and hands it to the active profile.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class CharacterController2D : CharacterBody2D
{
    /// <summary>
    /// The starting profile. Defaults to the first <see cref="MovementProfile2D"/> child,
    /// or to a <see cref="VectorMovement2D"/> if there is none.
    /// </summary>
    [Export]
    public MovementProfile2D? Profile { get; private set; }

    /// <summary>
    /// Defaults to the first <see cref="InputHandlerComponent"/> child. Without one the
    /// character only moves by code, which is what NPCs want.
    /// </summary>
    [Export]
    public InputHandlerComponent? InputHandler { get; private set; }

    /// <summary>
    /// How close to a <see cref="MoveTo"/> target counts as reaching it.
    /// </summary>
    [Export]
    public float ArrivalDistance { get; private set; } = 4f;

    /// <summary>
    /// How fast the velocity from <see cref="ApplyExternalForce"/> dies away, in px/s².
    /// </summary>
    [Export]
    public float ExternalDrag { get; private set; } = 1200f;

    /// <summary>
    /// <see cref="ActualVelocity"/> changed. Drive animations and facing from this.
    /// </summary>
    [Signal]
    public delegate void VelocityChangedEventHandler(Vector2 velocity);

    /// <summary>
    /// Emitted after every profile switch. <paramref name="previous"/> is null for the
    /// starting profile.
    /// </summary>
    [Signal]
    public delegate void MovementProfileChangedEventHandler(
        MovementProfile2D? previous,
        MovementProfile2D current
    );

    /// <summary>
    /// The <see cref="MoveTarget"/> was reached.
    /// </summary>
    [Signal]
    public delegate void TargetReachedEventHandler();

    private StateMachine<MovementProfile2D>? _profiles;
    private Vector2 _scriptedDirection;
    private bool _jumpRequested;

    public MovementProfile2D? CurrentProfile => _profiles?.Current;

    public bool IsInputLocked { get; private set; }

    /// <summary>
    /// Where the character is heading, from <see cref="MoveTo"/> or the input handler.
    /// </summary>
    public Vector2? MoveTarget { get; private set; }

    /// <summary>
    /// The displacement of the last physics tick per second, however the profile moved the
    /// body. <c>Velocity</c> is only what <c>MoveAndSlide</c>-based profiles steer with.
    /// </summary>
    public Vector2 ActualVelocity { get; private set; }

    /// <summary>
    /// What is left of the velocity from <see cref="ApplyExternalForce"/>, in px/s.
    /// </summary>
    public Vector2 ExternalVelocity { get; private set; }

    public override void _Ready()
    {
        InputHandler ??= FirstChild<InputHandlerComponent>();

        var profile = Profile ?? FirstChild<MovementProfile2D>();
        if (profile is null)
        {
            profile = new VectorMovement2D { Name = nameof(VectorMovement2D) };
            AddChild(profile, false, InternalMode.Back);
        }

        _profiles = new StateMachine<MovementProfile2D>(profile);
        _profiles.StateChanged += OnProfileChanged;
        Register(profile);
        _profiles.Start();
        EmitSignal(SignalName.MovementProfileChanged, default(Variant), profile);
    }

    public override void _PhysicsProcess(double delta)
    {
        if (CurrentProfile is not { } profile)
        {
            return;
        }

        var start = GlobalPosition;
        profile.Move(this, GatherInput(), delta);
        ApplyExternalVelocity(profile, (float)delta);

        if (MoveTarget is { } target && profile.HasArrived(this, target))
        {
            MoveTarget = null;
            EmitSignal(SignalName.TargetReached);
        }

        var velocity = delta > 0 ? (GlobalPosition - start) / (float)delta : Vector2.Zero;
        if (!velocity.IsEqualApprox(ActualVelocity))
        {
            ActualVelocity = velocity;
            EmitSignal(SignalName.VelocityChanged, velocity);
        }
    }

    /// <summary>
    /// Switches the movement style. The body keeps its velocity; the old profile's
    /// <c>Exit</c> runs, then the new one's <c>Enter</c>, then
    /// <see cref="MovementProfileChanged"/> is emitted. Returns false if the profile is
    /// null or already current. A switch requested from inside <c>Enter</c> or
    /// <c>Exit</c> is queued until the running one completes.
    /// </summary>
    public bool SetMovementProfile(MovementProfile2D? profile)
    {
        if (profile is null)
        {
            GD.PushError($"CharacterController2D '{Name}': cannot switch to a null profile.");
            return false;
        }

        if (_profiles is null)
        {
            // Not ready yet: this becomes the starting profile.
            Profile = profile;
            return true;
        }

        Register(profile);
        return _profiles.TransitionTo(profile);
    }

    /// <summary>
    /// Silences the input handler, e.g. during a cutscene or a stun. Movement by code
    /// still works.
    /// </summary>
    public void LockInput(bool locked)
    {
        IsInputLocked = locked;
    }

    /// <summary>
    /// Steers by code until changed. Player input overrides it while there is any, and a
    /// non-zero direction replaces the <see cref="MoveTarget"/>.
    /// </summary>
    public void SetMoveDirection(Vector2 direction)
    {
        _scriptedDirection = direction.LimitLength();
        if (direction != Vector2.Zero)
        {
            MoveTarget = null;
        }
    }

    /// <summary>
    /// Heads for a world position until it is reached (<see cref="TargetReached"/>),
    /// replaced, <see cref="Stop"/>ped, or the player steers.
    /// </summary>
    public void MoveTo(Vector2 worldPosition)
    {
        _scriptedDirection = Vector2.Zero;
        MoveTarget = worldPosition;
    }

    /// <summary>
    /// Clears the target and the scripted direction.
    /// </summary>
    public void Stop()
    {
        _scriptedDirection = Vector2.Zero;
        MoveTarget = null;
    }

    /// <summary>
    /// Requests a jump on the next tick, like a jump press. Profiles that don't jump ignore it.
    /// </summary>
    public void Jump()
    {
        _jumpRequested = true;
    }

    /// <summary>
    /// Knockback, explosions, wind: adds to a velocity (px/s) that moves the body on top
    /// of the profile's own motion and dies away by <see cref="ExternalDrag"/>. Call it
    /// once for a kick, or every physics frame for a continuous push. Scaled by the
    /// active profile's <see cref="MovementProfile2D.ExternalForceScale"/>.
    /// </summary>
    public void ApplyExternalForce(Vector2 force)
    {
        ExternalVelocity += force * (CurrentProfile?.ExternalForceScale ?? 1f);
    }

    private MovementInput GatherInput()
    {
        // Read even when locked, so that presses made meanwhile don't fire on unlock.
        var read = InputHandler?.Read() ?? default;
        if (IsInputLocked)
        {
            read = default;
        }

        if (read.Target is { } target)
        {
            MoveTarget = target;
        }

        var direction = read.Direction.LimitLength();
        if (direction != Vector2.Zero)
        {
            MoveTarget = null;
        }
        else
        {
            direction = _scriptedDirection;
        }

        var jump = read.JumpPressed || _jumpRequested;
        _jumpRequested = false;
        return new MovementInput(direction, MoveTarget, jump, read.JumpHeld);
    }

    // Its own move after the profile's, so it works however the profile moves the body.
    private void ApplyExternalVelocity(MovementProfile2D profile, float delta)
    {
        if (profile.ExternalForceScale <= 0)
        {
            ExternalVelocity = Vector2.Zero;
        }

        if (ExternalVelocity == Vector2.Zero)
        {
            return;
        }

        if (MoveAndCollide(ExternalVelocity * delta) is { } collision)
        {
            var normal = collision.GetNormal();
            ExternalVelocity = ExternalVelocity.Slide(normal);
            MoveAndCollide(collision.GetRemainder().Slide(normal));
        }

        ExternalVelocity = ExternalVelocity.MoveToward(Vector2.Zero, ExternalDrag * delta);
    }

    private void Register(MovementProfile2D profile)
    {
        _profiles?.Configure(profile, _ => profile.Enter(this), _ => profile.Exit(this));
    }

    private void OnProfileChanged(MovementProfile2D previous, MovementProfile2D current)
    {
        EmitSignal(SignalName.MovementProfileChanged, previous, current);
    }

    private T? FirstChild<T>()
        where T : Node
    {
        foreach (var child in GetChildren())
        {
            if (child is T match)
            {
                return match;
            }
        }

        return null;
    }
}
