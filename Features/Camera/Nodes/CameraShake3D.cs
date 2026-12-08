#nullable enable

using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Camera.Utils;

namespace Ouranos.Foundry.Features.Camera.Nodes;

/// <summary>
/// Shakes its parent <c>Camera3D</c> by trauma: <c>AddTrauma</c> on a hit or an explosion,
/// and the shake (trauma squared) fades as trauma decays. It adds to the camera's
/// <c>HOffset</c>/<c>VOffset</c> and rotation, and takes away exactly what it added, so it
/// works alongside a follow or a first-person look that turns the camera. It does nothing per
/// frame while there is no trauma.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class CameraShake3D : Node
{
    private const ulong NoiseSalt = 6901;

    /// <summary>Trauma lost per second.</summary>
    [Export(PropertyHint.Range, "0,5,0.05,or_greater")]
    public float Decay { get; private set; } = 1f;

    /// <summary>The horizontal and vertical offset at full trauma, in metres.</summary>
    [Export]
    public Vector2 MaxOffset { get; private set; } = new(0.2f, 0.15f);

    /// <summary>The pitch, yaw and roll at full trauma.</summary>
    [Export(PropertyHint.Range, "0,45,0.1,radians_as_degrees")]
    public float MaxRotation { get; private set; } = Mathf.DegToRad(2f);

    /// <summary>How fast the shake moves, in noise cycles per second.</summary>
    [Export(PropertyHint.Range, "1,60,0.5,or_greater")]
    public float Frequency { get; private set; } = 20f;

    /// <summary>Seeds the noise: the same seed gives the same shake.</summary>
    [Export]
    public long Seed { get; private set; }

    /// <summary>The current trauma, from 0 to 1.</summary>
    public float Trauma { get; private set; }

    private Camera3D? _camera;
    private FastNoiseLite? _noise;
    private float _time;
    private Vector2 _appliedOffset;
    private Quaternion _appliedRotation = Quaternion.Identity;

    public override void _Ready()
    {
        _camera = GetParent() as Camera3D;
        if (_camera is null)
        {
            GD.PushError($"CameraShake3D: {GetPath()} must be the child of a Camera3D.");
        }

        _noise = new FastNoiseLite
        {
            Seed = new SeededRng((ulong)Seed, NoiseSalt).Next(),
            Frequency = 1f,
        };
        SetProcess(_camera is not null && Trauma > 0f);
    }

    public override void _ExitTree()
    {
        Apply(Vector2.Zero, Quaternion.Identity);
    }

    public override void _Process(double delta)
    {
        if (_noise is null)
        {
            return;
        }

        _time += (float)delta * Frequency;
        Trauma = CameraMath.DecayTrauma(Trauma, Decay, (float)delta);
        var amount = CameraMath.ShakeAmount(Trauma);
        Apply(
            new Vector2(_noise.GetNoise2D(_time, 0f), _noise.GetNoise2D(_time, 100f))
                * MaxOffset
                * amount,
            Quaternion.FromEuler(
                new Vector3(
                    _noise.GetNoise2D(_time, 200f),
                    _noise.GetNoise2D(_time, 300f),
                    _noise.GetNoise2D(_time, 400f)
                )
                    * MaxRotation
                    * amount
            )
        );
        SetProcess(Trauma > 0f);
    }

    /// <summary>
    /// Adds trauma, up to 1. A light hit is around 0.2 and a big explosion 0.6 or more.
    /// A negative amount calms the shake.
    /// </summary>
    public void AddTrauma(float amount)
    {
        Trauma = Mathf.Clamp(Trauma + amount, 0f, 1f);
        SetProcess(_camera is not null);
    }

    // Swaps last frame's contribution for this frame's, leaving the rest of the value alone.
    // The rotation is applied in the camera's own space, as a quaternion, so it also works on
    // a camera that looks straight down.
    private void Apply(Vector2 offset, Quaternion rotation)
    {
        if (_camera is null || !IsInstanceValid(_camera))
        {
            return;
        }

        _camera.HOffset += offset.X - _appliedOffset.X;
        _camera.VOffset += offset.Y - _appliedOffset.Y;
        _appliedOffset = offset;

        if (rotation != _appliedRotation)
        {
            _camera.Quaternion = (
                _camera.Quaternion * _appliedRotation.Inverse() * rotation
            ).Normalized();
            _appliedRotation = rotation;
        }
    }
}
