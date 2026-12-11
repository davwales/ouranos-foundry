#nullable enable

using System;
using System.Globalization;
using System.Linq;
using System.Reflection;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// What a dialogue value is (a <c>double</c>, <c>bool</c> or <c>string</c>) and how one is
/// checked, shown and passed to and from the C# functions scripts call.
/// </summary>
internal static class DialogueValue
{
    private static readonly Type[] FunctionTypes =
    [
        typeof(double),
        typeof(float),
        typeof(int),
        typeof(long),
        typeof(bool),
        typeof(string),
    ];

    public static double Number(object value)
    {
        return value as double? ?? throw Mismatch("a number", value);
    }

    public static bool Bool(object value)
    {
        return value as bool? ?? throw Mismatch("a bool", value);
    }

    /// <summary>The value as interpolation shows it: 3, 2.5, true, hello.</summary>
    public static string Text(object value)
    {
        return value switch
        {
            double number => number.ToString(CultureInfo.InvariantCulture),
            bool flag => flag ? "true" : "false",
            _ => value.ToString() ?? "",
        };
    }

    /// <summary>A short description for error messages, e.g. <c>the string "abc"</c>.</summary>
    public static string Describe(object value)
    {
        return value switch
        {
            double => $"the number {Text(value)}",
            bool => $"the bool {Text(value)}",
            _ => $"the string \"{value}\"",
        };
    }

    private static DialogueException Mismatch(string expected, object value)
    {
        return new DialogueException($"Expected {expected}, got {Describe(value)}.");
    }

    /// <summary>A C# value as a dialogue value: numbers of any type become doubles.</summary>
    public static object ToValue(object value)
    {
        return value is bool or string ? value : Convert.ToDouble(value);
    }

    private static object? ToParameter(object value, Type type, string function)
    {
        if (type == typeof(string))
        {
            return Text(value);
        }

        if (type == typeof(bool))
        {
            return Bool(value);
        }

        var number = Number(value);
        return type == typeof(double) || type == typeof(float) || number == Math.Floor(number)
            ? Convert.ChangeType(number, type)
            : throw new DialogueException($"{function}() needs a whole number, not {number}.");
    }

    /// <summary>
    /// Wraps a C# delegate as a script function: checks the argument count, converts each
    /// argument to its parameter's type and the result back to a dialogue value. Throws when
    /// a parameter or the result isn't a type scripts can hold.
    /// </summary>
    public static Func<object[], object> Wrap(string name, Delegate function)
    {
        var parameters = function.Method.GetParameters();
        if (
            !parameters
                .Select(parameter => parameter.ParameterType)
                .Append(function.Method.ReturnType)
                .All(FunctionTypes.Contains)
        )
        {
            throw new ArgumentException(
                $"Dialogue function '{name}' must take and return double, float, int, long, bool or string.",
                nameof(function)
            );
        }

        var required = parameters.Count(parameter => !parameter.HasDefaultValue);
        return args =>
        {
            if (args.Length < required || args.Length > parameters.Length)
            {
                throw new DialogueException(
                    $"{name}() takes {(required < parameters.Length ? $"{required} to " : "")}{parameters.Length} arguments, not {args.Length}."
                );
            }

            var values = parameters.Select(
                (parameter, i) =>
                    i < args.Length
                        ? ToParameter(args[i], parameter.ParameterType, name)
                        : parameter.DefaultValue
            );
            try
            {
                return ToValue(
                    function.DynamicInvoke([.. values])
                        ?? throw new DialogueException($"{name}() returned nothing.")
                );
            }
            catch (TargetInvocationException e) when (e.InnerException is { } inner)
            {
                throw new DialogueException($"{name}() failed: {inner.Message}");
            }
        };
    }
}
