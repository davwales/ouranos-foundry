#nullable enable

using System;
using Godot;

namespace Ouranos.Foundry.Features.DebugTools.Utils;

/// <summary>The font of the debug UI, and the size that suits a viewport.</summary>
public static class DebugFont
{
    /// <summary>The smallest automatic size: below this, text stops being readable.</summary>
    public const int MinAutoSize = 8;

    /// <summary>The largest automatic size, reached at a viewport about 630 px tall.</summary>
    public const int MaxAutoSize = 14;

    private const float ViewportHeightPerPixel = 45f;

    public static Font Create()
    {
        return new SystemFont
        {
            FontNames = ["monospace", "Consolas", "Menlo", "DejaVu Sans Mono", "Courier New"],
        };
    }

    /// <summary>
    /// A font size in proportion to the viewport's height, so a low-resolution game (a
    /// 320x180 viewport stretched over the window) gets small text and not a console that
    /// fills the screen. Between <see cref="MinAutoSize"/> and <see cref="MaxAutoSize"/>.
    /// </summary>
    public static int AutoSize(float viewportHeight)
    {
        var size = (int)MathF.Round(viewportHeight / ViewportHeightPerPixel);
        return Math.Clamp(size, MinAutoSize, MaxAutoSize);
    }

    /// <summary>
    /// <paramref name="configured"/> if it is positive, otherwise the automatic size for
    /// <paramref name="viewport"/>.
    /// </summary>
    public static int Resolve(int configured, Viewport? viewport)
    {
        if (configured > 0)
        {
            return configured;
        }

        return viewport is null ? MaxAutoSize : AutoSize(viewport.GetVisibleRect().Size.Y);
    }
}
