#nullable enable

using Godot;
using Ouranos.Foundry.Features.Camera.Types;

namespace Ouranos.Foundry.Features.Camera.Utils;

public static class CameraPixelSnapExtensions
{
    /// <summary>Whether a node with this setting snaps <paramref name="camera"/> to pixels.</summary>
    public static bool AppliesTo(this CameraPixelSnap snap, Camera2D camera)
    {
        return snap switch
        {
            CameraPixelSnap.On => true,
            CameraPixelSnap.Off => false,
            _ => camera.GetViewport()?.Snap2DTransformsToPixel ?? false,
        };
    }
}
