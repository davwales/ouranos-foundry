#nullable enable

using Godot;
using Range = Godot.Range;

namespace Ouranos.Foundry.Features.Health.Utils;

/// <summary>
/// The flat-coloured <c>ProgressBar</c> the health monitors build when they aren't given a
/// bar of their own, and how they show health on any <c>Range</c>.
/// </summary>
public static class HealthBars
{
    public static ProgressBar Create(Vector2 size, Color fillColor, Color backgroundColor)
    {
        var bar = new ProgressBar
        {
            ShowPercentage = false,
            Step = 0,
            MouseFilter = Control.MouseFilterEnum.Ignore,
        };
        bar.AddThemeStyleboxOverride("fill", new StyleBoxFlat { BgColor = fillColor });
        bar.AddThemeStyleboxOverride("background", new StyleBoxFlat { BgColor = backgroundColor });

        // After the percentage text and the theme's styleboxes are gone: with them, the
        // bar can't be thinner than a line of text.
        bar.CustomMinimumSize = size;
        bar.Size = size;
        return bar;
    }

    /// <summary>
    /// Sets the bar's range to 0..<paramref name="max"/> and its value to
    /// <paramref name="current"/>. Without a max, the bar is empty.
    /// </summary>
    public static void Show(Range? bar, float current, float max)
    {
        if (bar is null)
        {
            return;
        }

        bar.MinValue = 0;
        bar.MaxValue = max > 0f ? max : 1f;
        bar.Value = max > 0f ? current : 0f;
    }
}
