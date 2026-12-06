#nullable enable

using Godot;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// Follows a <see cref="Path2D"/>, with input moving the body sideways across the track.
/// Sets the position directly, so the body doesn't collide while it is on the rail.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class RailMovement2D : MovementProfile2D
{
    [Export]
    public Path2D? Path { get; private set; }

    /// <summary>
    /// Automatic travel along the path, in px/s. 0 leaves it to <see cref="InputSpeed"/>.
    /// </summary>
    [Export]
    public float Speed { get; private set; } = 150f;

    /// <summary>
    /// Extra px/s along the track from input that points along it (backwards if against it).
    /// </summary>
    [Export]
    public float InputSpeed { get; private set; }

    [Export]
    public float LateralSpeed { get; private set; } = 200f;

    /// <summary>
    /// How far the body can move to either side of the track. 0 pins it to the track.
    /// </summary>
    [Export]
    public float MaxOffset { get; private set; } = 48f;

    [Export]
    public bool Loop { get; private set; }

    /// <summary>
    /// The end of a non-looping path was reached.
    /// </summary>
    [Signal]
    public delegate void PathCompletedEventHandler();

    private float _offset;
    private bool _completed;

    /// <summary>
    /// Distance travelled along the path, in pixels.
    /// </summary>
    public double Progress { get; private set; }

    public override float ExternalForceScale => 0f;

    public override void Enter(CharacterController2D body)
    {
        body.Velocity = Vector2.Zero;
        _offset = 0f;
        _completed = false;

        if (Path?.Curve is not { } curve)
        {
            GD.PushWarning($"RailMovement2D '{Name}': no Path with a curve is assigned.");
            return;
        }

        Progress = curve.GetClosestOffset(Path.ToLocal(body.GlobalPosition));
        body.GlobalPosition = TrackAt(Path, curve).Origin;
    }

    public override void Move(CharacterController2D body, MovementInput input, double delta)
    {
        if (Path?.Curve is not { } curve || curve.GetBakedLength() <= 0)
        {
            return;
        }

        var track = TrackAt(Path, curve);
        var forward = Speed + InputSpeed * input.Direction.Dot(track.X);
        SetProgress(Progress + forward * delta);
        _offset = Mathf.Clamp(
            _offset + input.Direction.Dot(track.Y) * LateralSpeed * (float)delta,
            -MaxOffset,
            MaxOffset
        );

        track = TrackAt(Path, curve);
        body.GlobalPosition = track.Origin + track.Y * _offset;

        var atEnd = !Loop && Progress >= curve.GetBakedLength();
        if (atEnd && !_completed)
        {
            EmitSignal(SignalName.PathCompleted);
        }

        _completed = atEnd;
    }

    /// <summary>
    /// Jumps to a distance along the path. It wraps around on a looping path and is
    /// clamped to the path's ends otherwise.
    /// </summary>
    public void SetProgress(double progress)
    {
        var length = Path?.Curve?.GetBakedLength() ?? 0f;
        Progress =
            Loop && length > 0 ? Mathf.PosMod(progress, length) : Mathf.Clamp(progress, 0, length);
    }

    // The track's frame in world space: X points along the path and Y across it.
    private Transform2D TrackAt(Path2D path, Curve2D curve)
    {
        return (
            path.GlobalTransform * curve.SampleBakedWithRotation((float)Progress)
        ).Orthonormalized();
    }
}
