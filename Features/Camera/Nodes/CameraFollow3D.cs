#nullable enable

using Godot;
using Ouranos.Foundry.Features.Camera.Utils;

namespace Ouranos.Foundry.Features.Camera.Nodes;

/// <summary>
/// Makes its parent <c>Camera3D</c> follow a target smoothly, at a fixed offset, with an
/// optional dead zone and look-ahead. It moves the camera and never turns it, so it suits
/// top-down, isometric, side-on and fixed-angle third-person cameras.
/// <para>The camera is made top-level, so it can be a child of what it follows.</para>
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class CameraFollow3D : Node
{
    /// <summary>What to follow. Unset, it is the camera's parent.</summary>
    [Export]
    public Node3D? Target { get; private set; }

    /// <summary>
    /// Where the camera settles, relative to the target, in world axes. Zero keeps the offset
    /// the scene gave the camera from its first target.
    /// </summary>
    [Export]
    public Vector3 Offset { get; private set; }

    /// <summary>
    /// Seconds the camera takes to cover half the distance left to where it is going. 0 locks
    /// it on.
    /// </summary>
    [Export(PropertyHint.Range, "0,1,0.01,or_greater,suffix:s")]
    public float Smoothing { get; private set; } = 0.1f;

    /// <summary>
    /// How far the target may move from its resting place in the view along each world axis
    /// before the camera follows.
    /// </summary>
    [Export]
    public Vector3 DeadZone { get; private set; }

    /// <summary>How far the camera leads the target, in seconds of the target's velocity.</summary>
    [Export(PropertyHint.Range, "0,1,0.01,or_greater,suffix:s")]
    public float LookAhead { get; private set; }

    /// <summary>
    /// Seconds the lead takes to cover half the way to where it should be, so turning
    /// around pans the view instead of snapping it, and the uneven velocity of a physics
    /// body sampled per frame averages out. 0: no easing.
    /// </summary>
    [Export(PropertyHint.Range, "0,1,0.01,or_greater,suffix:s")]
    public float LookAheadSmoothing { get; private set; } = 0.15f;

    /// <summary>
    /// The fastest the lead moves, in metres a second. 0: no limit. With
    /// <see cref="LookAheadSmoothing"/> at 0 the lead moves at exactly this speed and then
    /// holds, without the slow tail of an eased one.
    /// </summary>
    [Export(PropertyHint.Range, "0,50,0.1,or_greater,suffix:m/s")]
    public float LookAheadSpeed { get; private set; }

    private Camera3D? _camera;
    private Vector3 _lastTargetPosition;
    private Vector3 _lookAhead;

    public override void _Ready()
    {
        _camera = GetParent() as Camera3D;
        if (_camera is null)
        {
            GD.PushError($"CameraFollow3D: {GetPath()} must be the child of a Camera3D.");
            SetProcess(false);
            return;
        }

        var target = Target ?? _camera.GetParent() as Node3D;

        // Top-level, so a camera inside its target isn't also carried along and turned by it.
        _camera.TopLevel = true;
        SetTarget(target);
        SnapToTarget();
    }

    public override void _Process(double delta)
    {
        if (_camera is null || !IsInstanceValid(Target) || delta <= 0)
        {
            return;
        }

        var step = (float)delta;
        var targetPosition = Target.GlobalPosition + Offset;
        var velocity = (targetPosition - _lastTargetPosition) / step;
        _lastTargetPosition = targetPosition;
        _lookAhead = MoveLookAhead(velocity * LookAhead, step);

        var position = _camera.GlobalPosition;
        var destination =
            position + CameraMath.DeadZoneShift(targetPosition + _lookAhead - position, DeadZone);
        _camera.GlobalPosition = position.Lerp(
            destination,
            CameraMath.SmoothingWeight(Smoothing, step)
        );
    }

    private Vector3 MoveLookAhead(Vector3 lead, float delta)
    {
        var eased = _lookAhead.Lerp(lead, CameraMath.SmoothingWeight(LookAheadSmoothing, delta));
        return LookAheadSpeed > 0f ? _lookAhead.MoveToward(eased, LookAheadSpeed * delta) : eased;
    }

    /// <summary>Follows another target, gliding to it. Null stops the camera where it is.</summary>
    public void SetTarget(Node3D? target)
    {
        Target = target;
        _lookAhead = Vector3.Zero;
        if (target is null)
        {
            return;
        }

        if (Offset == Vector3.Zero && _camera is not null)
        {
            Offset = _camera.GlobalPosition - target.GlobalPosition;
        }

        _lastTargetPosition = target.GlobalPosition + Offset;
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

        _lookAhead = Vector3.Zero;
        _lastTargetPosition = Target.GlobalPosition + Offset;
        _camera.GlobalPosition = _lastTargetPosition;
    }
}
