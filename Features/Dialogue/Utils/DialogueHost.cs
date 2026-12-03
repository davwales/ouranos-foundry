#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// The default <c>IDialogueHost</c>: variables and visit counts in dictionaries, and a table
/// of functions. Register any delegate whose parameters and return type are <c>double</c>,
/// <c>float</c>, <c>int</c>, <c>long</c>, <c>bool</c>, <c>string</c> or
/// <c>DialogueValue</c>; parameters with default values are optional.
/// </summary>
public class DialogueHost : IDialogueHost
{
    private readonly Dictionary<string, DialogueValue> _variables = [];
    private readonly Dictionary<string, int> _visits = [];
    private readonly Dictionary<
        string,
        Func<IReadOnlyList<DialogueValue>, DialogueValue>
    > _functions = [];

    public IReadOnlyDictionary<string, DialogueValue> Variables => _variables;

    public IReadOnlyDictionary<string, int> VisitCounts => _visits;

    /// <summary>Returns translations for <c>Localize</c>; null means none.</summary>
    public Func<string, string?>? Localizer { get; set; }

    public bool TryGetVariable(string name, out DialogueValue value)
    {
        return _variables.TryGetValue(name, out value);
    }

    public void SetVariable(string name, DialogueValue value)
    {
        _variables[name] = value;
    }

    public bool RemoveVariable(string name)
    {
        return _variables.Remove(name);
    }

    public int GetVisitCount(string node)
    {
        return _visits.GetValueOrDefault(node);
    }

    public void MarkVisited(string node)
    {
        _visits[node] = GetVisitCount(node) + 1;
    }

    public void SetVisitCount(string node, int count)
    {
        _visits[node] = count;
    }

    /// <summary>Forgets every variable and visit count.</summary>
    public void Clear()
    {
        _variables.Clear();
        _visits.Clear();
    }

    public string? Localize(string lineId)
    {
        return Localizer?.Invoke(lineId);
    }

    /// <summary>Adds or replaces a function scripts can call, e.g. <c>has_item("key")</c>.</summary>
    public void RegisterFunction(string name, Delegate function)
    {
        _functions[name] = Bind(name, function);
    }

    /// <summary>Adds or replaces a function that takes the raw argument values.</summary>
    public void RegisterFunction(
        string name,
        Func<IReadOnlyList<DialogueValue>, DialogueValue> function
    )
    {
        _functions[name] = function;
    }

    public bool UnregisterFunction(string name)
    {
        return _functions.Remove(name);
    }

    public bool HasFunction(string name)
    {
        return _functions.ContainsKey(name);
    }

    public bool TryCallFunction(
        string name,
        IReadOnlyList<DialogueValue> args,
        out DialogueValue result
    )
    {
        if (!_functions.TryGetValue(name, out var function))
        {
            result = default;
            return false;
        }

        result = function(args);
        return true;
    }

    // Wraps a typed delegate: converts the arguments, checks their count, converts the result.
    private static Func<IReadOnlyList<DialogueValue>, DialogueValue> Bind(
        string name,
        Delegate function
    )
    {
        var parameters = function.Method.GetParameters();
        if (
            !parameters.All(parameter => IsSupported(parameter.ParameterType))
            || !IsSupported(function.Method.ReturnType)
        )
        {
            throw new ArgumentException(
                $"Dialogue function '{name}' must take and return double, float, int, long, bool, string or DialogueValue.",
                nameof(function)
            );
        }

        var required = parameters.Count(parameter => !parameter.HasDefaultValue);
        return args =>
        {
            if (args.Count < required || args.Count > parameters.Length)
            {
                var expected =
                    required == parameters.Length
                        ? $"{required}"
                        : $"{required} to {parameters.Length}";
                throw new DialogueException(
                    $"{name}() takes {expected} arguments, not {args.Count}."
                );
            }

            var values = new object?[parameters.Length];
            for (var i = 0; i < parameters.Length; i++)
            {
                values[i] =
                    i < args.Count
                        ? FromValue(args[i], parameters[i].ParameterType, name)
                        : parameters[i].DefaultValue;
            }

            try
            {
                return ToValue(function.DynamicInvoke(values));
            }
            catch (TargetInvocationException e) when (e.InnerException is { } inner)
            {
                throw inner as DialogueException
                    ?? new DialogueException($"{name}() failed: {inner.Message}");
            }
        };
    }

    private static bool IsSupported(Type type)
    {
        return type == typeof(double)
            || type == typeof(float)
            || type == typeof(int)
            || type == typeof(long)
            || type == typeof(bool)
            || type == typeof(string)
            || type == typeof(DialogueValue);
    }

    private static object FromValue(DialogueValue value, Type type, string function)
    {
        if (type == typeof(DialogueValue))
        {
            return value;
        }

        if (type == typeof(string))
        {
            return value.ToString();
        }

        if (type == typeof(bool))
        {
            return value.AsBool();
        }

        var number = value.AsNumber();
        if (type == typeof(double))
        {
            return number;
        }

        if (type == typeof(float))
        {
            return (float)number;
        }

        if (number != Math.Floor(number))
        {
            throw new DialogueException($"{function}() needs a whole number, not {number}.");
        }

        return type == typeof(int) ? (int)number : (object)(long)number;
    }

    private static DialogueValue ToValue(object? result)
    {
        return result switch
        {
            DialogueValue value => value,
            bool flag => flag,
            string text => text,
            double number => number,
            float number => number,
            int number => number,
            long number => (double)number,
            _ => throw new DialogueException("A dialogue function returned nothing."),
        };
    }
}
