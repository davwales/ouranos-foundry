#nullable enable

using Godot;
using Ouranos.Foundry.Features.Camera.Types;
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

    /// <summary>
    /// Seconds the lead takes to cover half the way to where it should be, so turning
    /// around pans the view instead of snapping it, and the uneven velocity of a physics
    /// body sampled per frame averages out. 0: no easing.
    /// </summary>
    [Export(PropertyHint.Range, "0,1,0.01,or_greater,suffix:s")]
    public float LookAheadSmoothing { get; private set; } = 0.15f;

    /// <summary>
    /// The fastest the lead moves, in pixels a second. 0: no limit. With
    /// <see cref="LookAheadSmoothing"/> at 0 the lead moves at exactly this speed and then
    /// holds, without the slow tail of an eased one.
    /// </summary>
    [Export(PropertyHint.Range, "0,500,1,or_greater,suffix:px/s")]
    public float LookAheadSpeed { get; private set; }

    /// <summary>
    /// For pixel art: keeps a moving camera a whole number of pixels from its target. Both
    /// are drawn on whole pixels, so at any other distance the target flickers a pixel back
    /// and forth in the view while the camera keeps pace with it.
    /// </summary>
    [Export]
    public CameraPixelSnap PixelSnap { get; private set; } = CameraPixelSnap.FromViewport;

    private Camera2D? _camera;
    private Vector2 _lastTargetPosition;
    private Vector2 _lookAhead;

    // What pixel snapping added to the camera's position, taken back out before the next
    // move: smoothing from a rounded position would stall short of the target.
    private Vector2 _pixelShift;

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
        var position = ClampToLimits(_camera, _lastTargetPosition);
        Place(_camera, position, SnapToPixels(_camera, position, Target));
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
        _lookAhead = MoveLookAhead(velocity * LookAhead, delta);

        var from = _camera.GlobalPosition - _pixelShift;
        var destination =
            from + CameraMath.DeadZoneShift(targetPosition + _lookAhead - from, DeadZone);
        var position = ClampToLimits(
            _camera,
            from.Lerp(destination, CameraMath.SmoothingWeight(Smoothing, delta))
        );

        // Only a camera that moves has to keep in step with its target. One at rest along
        // an axis (the target is inside the dead zone, or the view is against a limit)
        // stays where it is instead of trembling as the target moves about.
        var current = _camera.GlobalPosition;
        var snapped = SnapToPixels(_camera, position, Target);
        Place(
            _camera,
            position,
            new Vector2(
                position.X == from.X ? current.X : snapped.X,
                position.Y == from.Y ? current.Y : snapped.Y
            )
        );
    }

    private Vector2 MoveLookAhead(Vector2 lead, float delta)
    {
        var eased = _lookAhead.Lerp(lead, CameraMath.SmoothingWeight(LookAheadSmoothing, delta));
        return LookAheadSpeed > 0f ? _lookAhead.MoveToward(eased, LookAheadSpeed * delta) : eased;
    }

    private Vector2 SnapToPixels(Camera2D camera, Vector2 position, Node2D target)
    {
        return PixelSnap.AppliesTo(camera)
            ? ClampToLimits(camera, CameraMath.SnapToPixelsFrom(position, target.GlobalPosition))
            : position;
    }

    /// <summary>
    /// Puts the camera at <paramref name="snapped"/>, remembering how far that is from
    /// <paramref name="position"/>, where the follow has it.
    /// </summary>
    private void Place(Camera2D camera, Vector2 position, Vector2 snapped)
    {
        camera.GlobalPosition = snapped;
        _pixelShift = snapped - position;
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
