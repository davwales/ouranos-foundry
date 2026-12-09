#nullable enable

using System;
using Godot;

namespace Ouranos.Foundry.Features.Camera.Utils;

/// <summary>
/// The arithmetic behind the camera nodes, shared by their 2D and 3D variants.
/// </summary>
public static class CameraMath
{
    /// <summary>Trauma after <paramref name="delta"/> seconds of linear decay, kept in 0..1.</summary>
    public static float DecayTrauma(float trauma, float decayPerSecond, float delta)
    {
        return Math.Clamp(trauma - (decayPerSecond * delta), 0f, 1f);
    }

    /// <summary>
    /// How hard to shake at a trauma of 0..1: its square, so small knocks barely register and
    /// big ones fall off smoothly.
    /// </summary>
    public static float ShakeAmount(float trauma)
    {
        var clamped = Math.Clamp(trauma, 0f, 1f);
        return clamped * clamped;
    }

    /// <summary>
    /// The share of the remaining distance to cover this frame so that half of it is covered
    /// every <paramref name="halfLife"/> seconds, whatever the frame rate. 1 when
    /// <paramref name="halfLife"/> is 0.
    /// </summary>
    public static float SmoothingWeight(float halfLife, float delta)
    {
        return halfLife <= 0f ? 1f : 1f - MathF.Pow(2f, -delta / halfLife);
    }

    /// <summary>
    /// How far a camera must move so that a point <paramref name="offset"/> away from it is
    /// back inside a dead zone reaching <paramref name="halfExtent"/> to either side. 0 while
    /// the point is inside.
    /// </summary>
    public static float DeadZoneShift(float offset, float halfExtent)
    {
        halfExtent = MathF.Max(halfExtent, 0f);
        return offset - Math.Clamp(offset, -halfExtent, halfExtent);
    }

    public static Vector2 DeadZoneShift(Vector2 offset, Vector2 halfExtents)
    {
        return new Vector2(
            DeadZoneShift(offset.X, halfExtents.X),
            DeadZoneShift(offset.Y, halfExtents.Y)
        );
    }

    public static Vector3 DeadZoneShift(Vector3 offset, Vector3 halfExtents)
    {
        return new Vector3(
            DeadZoneShift(offset.X, halfExtents.X),
            DeadZoneShift(offset.Y, halfExtents.Y),
            DeadZoneShift(offset.Z, halfExtents.Z)
        );
    }

    /// <summary>
    /// The place nearest <paramref name="position"/> that is a whole number of pixels from
    /// <paramref name="anchor"/>. Two things drawn on whole pixels keep their distance on
    /// screen only while they are a whole number of pixels apart.
    /// </summary>
    public static float SnapToPixelsFrom(float position, float anchor)
    {
        return anchor + MathF.Round(position - anchor, MidpointRounding.AwayFromZero);
    }

    public static Vector2 SnapToPixelsFrom(Vector2 position, Vector2 anchor)
    {
        return new Vector2(
            SnapToPixelsFrom(position.X, anchor.X),
            SnapToPixelsFrom(position.Y, anchor.Y)
        );
    }

    /// <summary>
    /// Keeps the centre of a view that reaches <paramref name="halfView"/> to either side
    /// inside <paramref name="min"/>..<paramref name="max"/>, so the view never shows what is
    /// beyond them. A view larger than the range is centred on it.
    /// </summary>
    public static float ClampViewCentre(float centre, float min, float max, float halfView)
    {
        var low = min + halfView;
        var high = max - halfView;
        return low > high ? (min + max) / 2f : Math.Clamp(centre, low, high);
    }
}
