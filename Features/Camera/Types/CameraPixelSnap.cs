#nullable enable

namespace Ouranos.Foundry.Features.Camera.Types;

/// <summary>
/// Whether a 2D camera node keeps what it does to the camera in whole pixels, for pixel art.
/// </summary>
public enum CameraPixelSnap
{
    /// <summary>
    /// On when the camera's viewport snaps 2D transforms to pixels (the project setting
    /// <c>rendering/2d/snap/snap_2d_transforms_to_pixel</c>), off otherwise.
    /// </summary>
    FromViewport,

    On,

    Off,
}
