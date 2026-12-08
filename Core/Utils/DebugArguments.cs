#nullable enable

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using Godot;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// Splits debug command lines into arguments and converts arguments to parameter types.
/// Engine-free, so it works in tests and on any thread.
/// </summary>
public static class DebugArguments
{
    /// <summary>
    /// Splits a line on whitespace. Single or double quotes group words into one argument
    /// (<c>say "hello there"</c>), and a backslash escapes the next character. An unclosed
    /// quote runs to the end of the line.
    /// </summary>
    public static List<string> Split(string line)
    {
        var parts = new List<string>();
        var current = new StringBuilder();
        var inToken = false;
        char? quote = null;

        for (var i = 0; i < line.Length; i++)
        {
            var c = line[i];
            if (c == '\\' && i + 1 < line.Length)
            {
                current.Append(line[++i]);
                inToken = true;
            }
            else if (quote is not null)
            {
                if (c == quote)
                {
                    quote = null;
                }
                else
                {
                    current.Append(c);
                }
            }
            else if (c is '"' or '\'')
            {
                quote = c;
                inToken = true;
            }
            else if (char.IsWhiteSpace(c))
            {
                if (inToken)
                {
                    parts.Add(current.ToString());
                    current.Clear();
                    inToken = false;
                }
            }
            else
            {
                current.Append(c);
                inToken = true;
            }
        }

        if (inToken)
        {
            parts.Add(current.ToString());
        }

        return parts;
    }

    /// <summary>
    /// Converts <paramref name="text"/> to <paramref name="type"/>: string, the integer and
    /// floating-point types, bool (<c>true</c>/<c>false</c>, <c>on</c>/<c>off</c>,
    /// <c>yes</c>/<c>no</c>, <c>1</c>/<c>0</c>), enums by name (any case) or number, and
    /// <c>Vector2</c>, <c>Vector2I</c>, <c>Vector3</c> and <c>Vector3I</c> as comma-separated
    /// components (<c>3,4</c> or <c>(3, 4)</c>). Numbers use the invariant culture.
    /// </summary>
    public static bool TryConvert(string text, Type type, out object? value)
    {
        value = null;
        var target = Nullable.GetUnderlyingType(type) ?? type;
        const NumberStyles integer = NumberStyles.Integer;
        const NumberStyles real = NumberStyles.Float | NumberStyles.AllowThousands;
        var culture = CultureInfo.InvariantCulture;

        if (target == typeof(string) || target == typeof(object))
        {
            value = text;
        }
        else if (target.IsEnum)
        {
            if (
                Enum.TryParse(target, text, ignoreCase: true, out var parsed)
                && parsed is not null
                && (Enum.IsDefined(target, parsed) || long.TryParse(text, integer, culture, out _))
            )
            {
                value = parsed;
            }
        }
        else if (target == typeof(bool))
        {
            value = ParseBool(text);
        }
        else if (target == typeof(int) && int.TryParse(text, integer, culture, out var i))
        {
            value = i;
        }
        else if (target == typeof(long) && long.TryParse(text, integer, culture, out var l))
        {
            value = l;
        }
        else if (target == typeof(ulong) && ulong.TryParse(text, integer, culture, out var u))
        {
            value = u;
        }
        else if (target == typeof(float) && float.TryParse(text, real, culture, out var f))
        {
            value = f;
        }
        else if (target == typeof(double) && double.TryParse(text, real, culture, out var d))
        {
            value = d;
        }
        else if (target == typeof(Vector2) && TryParseReals(text, 2, out var v2))
        {
            value = new Vector2(v2[0], v2[1]);
        }
        else if (target == typeof(Vector3) && TryParseReals(text, 3, out var v3))
        {
            value = new Vector3(v3[0], v3[1], v3[2]);
        }
        else if (target == typeof(Vector2I) && TryParseIntegers(text, 2, out var v2i))
        {
            value = new Vector2I(v2i[0], v2i[1]);
        }
        else if (target == typeof(Vector3I) && TryParseIntegers(text, 3, out var v3i))
        {
            value = new Vector3I(v3i[0], v3i[1], v3i[2]);
        }

        return value is not null;
    }

    /// <summary>A short, human name for a parameter type, used in error messages.</summary>
    public static string DescribeType(Type type)
    {
        var target = Nullable.GetUnderlyingType(type) ?? type;
        if (target.IsEnum)
        {
            return string.Join('|', Enum.GetNames(target)).ToLowerInvariant();
        }

        return target switch
        {
            _ when target == typeof(string) || target == typeof(object) => "text",
            _ when target == typeof(bool) => "on|off",
            _ when target == typeof(int) || target == typeof(long) || target == typeof(ulong) =>
                "a whole number",
            _ when target == typeof(float) || target == typeof(double) => "a number",
            _ when target == typeof(Vector2) || target == typeof(Vector2I) => "x,y",
            _ when target == typeof(Vector3) || target == typeof(Vector3I) => "x,y,z",
            _ => target.Name,
        };
    }

    /// <summary>
    /// Formats a command's return value for display: invariant numbers, lowercase bools, and
    /// null as nothing.
    /// </summary>
    public static string Format(object? value)
    {
        return value switch
        {
            null => "",
            bool b => b ? "true" : "false",
            float f => f.ToString("0.###", CultureInfo.InvariantCulture),
            double d => d.ToString("0.###", CultureInfo.InvariantCulture),
            IFormattable formattable => formattable.ToString(null, CultureInfo.InvariantCulture),
            _ => value.ToString() ?? "",
        };
    }

    /// <summary>Parses on/off style text, or returns null.</summary>
    public static bool? ParseBool(string text)
    {
        return text.ToLowerInvariant() switch
        {
            "true" or "on" or "yes" or "1" => true,
            "false" or "off" or "no" or "0" => false,
            _ => null,
        };
    }

    private static string[] SplitComponents(string text)
    {
        return text.Trim().TrimStart('(').TrimEnd(')').Split(',', StringSplitOptions.TrimEntries);
    }

    private static bool TryParseReals(string text, int count, out float[] values)
    {
        var parts = SplitComponents(text);
        values = new float[count];
        if (parts.Length != count)
        {
            return false;
        }

        for (var i = 0; i < count; i++)
        {
            if (
                !float.TryParse(
                    parts[i],
                    NumberStyles.Float,
                    CultureInfo.InvariantCulture,
                    out values[i]
                )
            )
            {
                return false;
            }
        }

        return true;
    }

    private static bool TryParseIntegers(string text, int count, out int[] values)
    {
        var parts = SplitComponents(text);
        values = new int[count];
        if (parts.Length != count)
        {
            return false;
        }

        for (var i = 0; i < count; i++)
        {
            if (
                !int.TryParse(
                    parts[i],
                    NumberStyles.Integer,
                    CultureInfo.InvariantCulture,
                    out values[i]
                )
            )
            {
                return false;
            }
        }

        return true;
    }
}
