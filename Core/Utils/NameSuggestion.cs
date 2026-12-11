#nullable enable

using System;
using System.Collections.Generic;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>Finds the name someone probably meant, for "did you mean" messages.</summary>
internal static class NameSuggestion
{
    /// <summary>
    /// The closest candidate by edit distance, counting a prefix (spa → spawn) or an abbreviation
    /// (dmg → damage) as close. Null when nothing is close enough to suggest.
    /// </summary>
    public static string? Closest(string name, IEnumerable<string> candidates)
    {
        string? best = null;
        var bestDistance = int.MaxValue;
        foreach (var candidate in candidates)
        {
            var distance = Distance(name.ToLowerInvariant(), candidate.ToLowerInvariant());
            if (candidate.StartsWith(name, StringComparison.OrdinalIgnoreCase))
            {
                distance = Math.Min(distance, 1);
            }
            else if (name.Length > 1 && IsAbbreviation(name, candidate))
            {
                distance = Math.Min(distance, 2);
            }

            if (distance < bestDistance)
            {
                best = candidate;
                bestDistance = distance;
            }
        }

        return bestDistance <= Math.Max(2, name.Length / 3) ? best : null;
    }

    // Whether every character of name appears in candidate, in order, starting with the first.
    private static bool IsAbbreviation(string name, string candidate)
    {
        if (char.ToLowerInvariant(name[0]) != char.ToLowerInvariant(candidate[0]))
        {
            return false;
        }

        var next = 0;
        foreach (var c in candidate)
        {
            if (next < name.Length && char.ToLowerInvariant(c) == char.ToLowerInvariant(name[next]))
            {
                next++;
            }
        }

        return next == name.Length;
    }

    private static int Distance(string a, string b)
    {
        var previous = new int[b.Length + 1];
        var current = new int[b.Length + 1];
        for (var j = 0; j <= b.Length; j++)
        {
            previous[j] = j;
        }

        for (var i = 1; i <= a.Length; i++)
        {
            current[0] = i;
            for (var j = 1; j <= b.Length; j++)
            {
                var cost = a[i - 1] == b[j - 1] ? 0 : 1;
                current[j] = Math.Min(
                    Math.Min(current[j - 1] + 1, previous[j] + 1),
                    previous[j - 1] + cost
                );
            }

            (previous, current) = (current, previous);
        }

        return previous[b.Length];
    }
}
