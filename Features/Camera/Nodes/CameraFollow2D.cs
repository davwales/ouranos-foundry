#nullable enable

using Godot;
using Ouranos.Foundry.Features.Camera.Utils;

namespace Ouranos.Foundry.Features.Camera.Nodes;

/// <summary>
/// Makes its parent <c>Camera2D</c> follow a target smoothly, with an optional dead zone and
/// look-ahead. It stays inside the camera's limits, so the view doesn't stick at an edge.
/// <para>
/// The camera is made top-level, so it can be a child of what it follows. Leave the camera's
/// own <c>PositionSmoothingEnabled</c> and drag margins off: this node replaces them.
/// </para>
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class CameraFollow2D : Node
{
    // Look-ahead eases in and out by itself, so turning around pans the view instead of
    // snapping it, and the uneven velocity of a physics body sampled per frame averages out.
    private const float LookAheadHalfLife = 0.15f;

    /// <summary>
    /// What to follow. Unset, it is the camera's parent, and <c>Offset</c> becomes the
    /// camera's position relative to it: the camera stays where the scene put it.
    /// </summary>
    [Export]
    public Node2D? Target { get; private set; }

    /// <summary>Where the camera settles, relative to the target.</summary>
    [Export]
    public Vector2 Offset { get; private set; }

    /// <summary>
    /// Seconds the camera takes to cover half the distance left to where it is going. 0 locks
    /// it on.
    /// </summary>
    [Export(PropertyHint.Range, "0,1,0.01,or_greater,suffix:s")]
    public float Smoothing { get; private set; } = 0.1f;

    /// <summary>
    /// How far, in pixels, the target may move from the centre along each axis before the
    /// camera follows.
    /// </summary>
    [Export]
    public Vector2 DeadZone { get; private set; }

    /// <summary>
    /// How far the camera leads the target, in seconds of the target's velocity along each
    /// axis. A side-scroller wants it on X only.
    /// </summary>
    [Export]
    public Vector2 LookAhead { get; private set; }

    private Camera2D? _camera;
    private Vector2 _lastTargetPosition;
    private Vector2 _lookAhead;

    public override void _Ready()
    {
        _camera = GetParent() as Camera2D;
        if (_camera is null)
        {
            GD.PushError($"CameraFollow2D: {GetPath()} must be the child of a Camera2D.");
            SetProcess(false);
            SetPhysicsProcess(false);
            return;
        }

        if (Target is null && _camera.GetParent() is Node2D parent)
        {
            Target = parent;
            Offset = _camera.GlobalPosition - parent.GlobalPosition;
        }

        // Top-level, so a camera inside its target isn't also carried along by it.
        var position = _camera.GlobalPosition;
        _camera.TopLevel = true;
        _camera.GlobalPosition = position;

        // Move when the camera scrolls, as its own smoothing would.
        var idle = _camera.ProcessCallback == Camera2D.Camera2DProcessCallback.Idle;
        SetProcess(idle);
        SetPhysicsProcess(!idle);
        SnapToTarget();
    }

    public override void _Process(double delta)
    {
        Follow((float)delta);
    }

    public override void _PhysicsProcess(double delta)
    {
        Follow((float)delta);
    }

    /// <summary>Follows another target, gliding to it. Null stops the camera where it is.</summary>
    public void SetTarget(Node2D? target)
    {
        Target = target;
        _lookAhead = Vector2.Zero;
        if (target is not null)
        {
            _lastTargetPosition = target.GlobalPosition + Offset;
        }
    }

    /// <summary>
    /// Puts the camera on the target at once, e.g. after entering a scene or teleporting.
    /// </summary>
    public void SnapToTarget()
    {
        if (_camera is null || !IsInstanceValid(Target))
        {
            return;
        }

        _lookAhead = Vector2.Zero;
        _lastTargetPosition = Target.GlobalPosition + Offset;
        _camera.GlobalPosition = ClampToLimits(_camera, _lastTargetPosition);
    }

    private void Follow(float delta)
    {
        if (_camera is null || !IsInstanceValid(Target) || delta <= 0f)
        {
            return;
        }

        var targetPosition = Target.GlobalPosition + Offset;
        var velocity = (targetPosition - _lastTargetPosition) / delta;
        _lastTargetPosition = targetPosition;
        _lookAhead = _lookAhead.Lerp(
            velocity * LookAhead,
            CameraMath.SmoothingWeight(LookAheadHalfLife, delta)
        );

        var position = _camera.GlobalPosition;
        var destination =
            position + CameraMath.DeadZoneShift(targetPosition + _lookAhead - position, DeadZone);
        position = position.Lerp(destination, CameraMath.SmoothingWeight(Smoothing, delta));
        _camera.GlobalPosition = ClampToLimits(_camera, position);
    }

    // The camera clamps what it shows to its limits but not its position. Left alone, the
    // position runs on past a limit and the view stays stuck there until it comes back.
    private static Vector2 ClampToLimits(Camera2D camera, Vector2 position)
    {
        if (!camera.LimitEnabled)
        {
            return position;
        }

        var halfView = camera.GetViewportRect().Size / camera.Zoom / 2f;
        return new Vector2(
            CameraMath.ClampViewCentre(position.X, camera.LimitLeft, camera.LimitRight, halfView.X),
            CameraMath.ClampViewCentre(position.Y, camera.LimitTop, camera.LimitBottom, halfView.Y)
        );
    }
}
