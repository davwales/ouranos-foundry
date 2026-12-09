#nullable enable

using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Camera.Types;
using Ouranos.Foundry.Features.Camera.Utils;

namespace Ouranos.Foundry.Features.Camera.Nodes;

/// <summary>
/// Shakes its parent <c>Camera2D</c> by trauma: <c>AddTrauma</c> on a hit or an explosion,
/// and the shake (trauma squared) fades as trauma decays. It adds to the camera's
/// <c>Offset</c>, and to its rotation when the camera's <c>IgnoreRotation</c> is off, and
/// takes away exactly what it added, so it works alongside anything else that moves the
/// camera. It does nothing per frame while there is no trauma.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class CameraShake2D : Node
{
    private const ulong NoiseSalt = 6900;

    /// <summary>Trauma lost per second.</summary>
    [Export(PropertyHint.Range, "0,5,0.05,or_greater")]
    public float Decay { get; private set; } = 1f;

    /// <summary>The offset at full trauma, in pixels.</summary>
    [Export]
    public Vector2 MaxOffset { get; private set; } = new(16f, 12f);

    /// <summary>The rotation at full trauma. Only shows when the camera's
    /// <c>IgnoreRotation</c> is off.</summary>
    [Export(PropertyHint.Range, "0,45,0.1,radians_as_degrees")]
    public float MaxRotation { get; private set; } = Mathf.DegToRad(2f);

    /// <summary>How fast the shake moves, in noise cycles per second.</summary>
    [Export(PropertyHint.Range, "1,60,0.5,or_greater")]
    public float Frequency { get; private set; } = 20f;

    /// <summary>Seeds the noise: the same seed gives the same shake.</summary>
    [Export]
    public long Seed { get; private set; }

    /// <summary>
    /// For pixel art: shakes the offset in whole pixels, so the shake doesn't shift the
    /// camera a fraction of a pixel from what it follows. The rotation isn't snapped.
    /// </summary>
    [Export]
    public CameraPixelSnap PixelSnap { get; private set; } = CameraPixelSnap.FromViewport;

    /// <summary>The current trauma, from 0 to 1.</summary>
    public float Trauma { get; private set; }

    private Camera2D? _camera;
    private FastNoiseLite? _noise;
    private float _time;
    private Vector2 _appliedOffset;
    private float _appliedRotation;

    public override void _Ready()
    {
        _camera = GetParent() as Camera2D;
        if (_camera is null)
        {
            GD.PushError($"CameraShake2D: {GetPath()} must be the child of a Camera2D.");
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
        Apply(Vector2.Zero, 0f);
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
            _noise.GetNoise2D(_time, 200f) * MaxRotation * amount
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
    private void Apply(Vector2 offset, float rotation)
    {
        if (_camera is null || !IsInstanceValid(_camera))
        {
            return;
        }

        offset = PixelSnap.AppliesTo(_camera) ? offset.Round() : offset;
        _camera.Offset += offset - _appliedOffset;
        _appliedOffset = offset;

        rotation = _camera.IgnoreRotation ? 0f : rotation;
        if (rotation != _appliedRotation)
        {
            _camera.Rotation += rotation - _appliedRotation;
            _appliedRotation = rotation;
        }
    }
}
