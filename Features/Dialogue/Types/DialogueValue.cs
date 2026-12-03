#nullable enable

using System;
using System.Globalization;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// A dialogue variable or expression value: a number, a string or a bool. Numbers are doubles,
/// as in Yarn Spinner. Converts implicitly from <c>double</c>, <c>int</c>, <c>bool</c> and
/// <c>string</c>.
/// </summary>
public readonly struct DialogueValue : IEquatable<DialogueValue>
{
    private readonly double _number;
    private readonly string? _string;
    private readonly bool _bool;

    private DialogueValue(DialogueValueType type, double number, string? text, bool flag)
    {
        Type = type;
        _number = number;
        _string = text;
        _bool = flag;
    }

    public DialogueValueType Type { get; }

    public static DialogueValue Number(double value)
    {
        return new DialogueValue(DialogueValueType.Number, value, null, false);
    }

    public static DialogueValue String(string value)
    {
        return new DialogueValue(DialogueValueType.String, 0, value, false);
    }

    public static DialogueValue Bool(bool value)
    {
        return new DialogueValue(DialogueValueType.Bool, 0, null, value);
    }

    /// <summary>The number. Throws a <c>DialogueException</c> for other types.</summary>
    public double AsNumber()
    {
        return Type == DialogueValueType.Number ? _number : throw Mismatch("a number");
    }

    /// <summary>The bool. Throws a <c>DialogueException</c> for other types.</summary>
    public bool AsBool()
    {
        return Type == DialogueValueType.Bool ? _bool : throw Mismatch("a bool");
    }

    /// <summary>The value as interpolation shows it: 3, 2.5, true, hello.</summary>
    public override string ToString()
    {
        return Type switch
        {
            DialogueValueType.Number => _number.ToString(CultureInfo.InvariantCulture),
            DialogueValueType.Bool => _bool ? "true" : "false",
            _ => _string ?? "",
        };
    }

    /// <summary>A short description for error messages, e.g. <c>the string "abc"</c>.</summary>
    public string Describe()
    {
        return Type switch
        {
            DialogueValueType.Number => $"the number {this}",
            DialogueValueType.Bool => $"the bool {this}",
            _ => $"the string \"{_string}\"",
        };
    }

    public bool Equals(DialogueValue other)
    {
        return Type == other.Type
            && Type switch
            {
                DialogueValueType.Number => _number.Equals(other._number),
                DialogueValueType.Bool => _bool == other._bool,
                _ => string.Equals(_string, other._string, StringComparison.Ordinal),
            };
    }

    public override bool Equals(object? obj)
    {
        return obj is DialogueValue other && Equals(other);
    }

    public override int GetHashCode()
    {
        return HashCode.Combine(Type, _number, _string, _bool);
    }

    public static bool operator ==(DialogueValue left, DialogueValue right)
    {
        return left.Equals(right);
    }

    public static bool operator !=(DialogueValue left, DialogueValue right)
    {
        return !left.Equals(right);
    }

    public static implicit operator DialogueValue(double value)
    {
        return Number(value);
    }

    public static implicit operator DialogueValue(int value)
    {
        return Number(value);
    }

    public static implicit operator DialogueValue(bool value)
    {
        return Bool(value);
    }

    public static implicit operator DialogueValue(string value)
    {
        return String(value);
    }

    private DialogueException Mismatch(string expected)
    {
        return new DialogueException($"Expected {expected}, got {Describe()}.");
    }
}
