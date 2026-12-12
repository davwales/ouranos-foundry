#nullable enable

using System;

namespace Ouranos.Foundry.Core.Utils;

internal static class CountdownText
{
    /// <summary>
    /// "x3 4.2": the count, if there is one, then the time left, if there is one, rounded
    /// up to whole units from 10 upwards.
    /// </summary>
    public static string Format(int? count, double? remaining)
    {
        var counted = count is null ? "" : $"x{count}";
        if (remaining is not { } left)
        {
            return counted;
        }

        // From 9.95 one decimal would round up to "10.0", so switch to whole units there.
        var time = left >= 9.95 ? $"{Math.Ceiling(left):0}" : $"{left:0.0}";
        return counted.Length > 0 ? $"{counted} {time}" : time;
    }
}
