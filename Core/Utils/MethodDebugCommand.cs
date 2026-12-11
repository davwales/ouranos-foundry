#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// A command that calls a C# method, converting the typed words to its parameters: defaults,
/// a trailing <c>params</c> array, and completion for bools and enums.
/// </summary>
internal sealed class MethodDebugCommand : DebugCommand
{
    private readonly MethodInfo _method;
    private readonly object? _target;
    private readonly ParameterInfo[] _parameters;
    private readonly bool _hasParams;

    public MethodDebugCommand(string name, string description, MethodInfo method, object? target)
        : base(name, description)
    {
        _method = method;
        _target = target;
        _parameters = method.GetParameters();
        _hasParams =
            _parameters.Length > 0 && _parameters[^1].IsDefined(typeof(ParamArrayAttribute));
        Usage = string.Join(' ', [Name, .. _parameters.Select(DescribeParameter)]);
    }

    public override GodotObject? Target => _target as GodotObject;

    public override string Usage { get; }

    public override DebugCommandResult Invoke(IReadOnlyList<string> args)
    {
        var fixedCount = _hasParams ? _parameters.Length - 1 : _parameters.Length;
        var required = _parameters.Take(fixedCount).Count(p => !p.IsOptional);
        if (args.Count < required || (!_hasParams && args.Count > fixedCount))
        {
            return DebugCommandResult.Error($"Usage: {Usage}");
        }

        var values = new object?[_parameters.Length];
        for (var i = 0; i < fixedCount; i++)
        {
            var parameter = _parameters[i];
            if (i >= args.Count)
            {
                values[i] = parameter.HasDefaultValue ? parameter.DefaultValue : Missing(parameter);
            }
            else if (
                !TryConvert(
                    args[i],
                    parameter,
                    parameter.ParameterType,
                    out values[i],
                    out var error
                )
            )
            {
                return error;
            }
        }

        if (_hasParams)
        {
            var parameter = _parameters[^1];
            var elementType = parameter.ParameterType.GetElementType() ?? typeof(object);
            var rest = args.Skip(fixedCount).ToList();
            var array = Array.CreateInstance(elementType, rest.Count);
            for (var i = 0; i < rest.Count; i++)
            {
                if (!TryConvert(rest[i], parameter, elementType, out var value, out var error))
                {
                    return error;
                }

                array.SetValue(value, i);
            }

            values[^1] = array;
        }

        var result = _method.Invoke(_target, values);
        return DebugCommandResult.Ok(
            _method.ReturnType == typeof(void) ? "" : DebugArguments.Format(result)
        );
    }

    public override IEnumerable<string> Candidates(int argumentIndex)
    {
        var parameter =
            argumentIndex < _parameters.Length ? _parameters[argumentIndex]
            : _hasParams ? _parameters[^1]
            : null;
        var type = parameter?.ParameterType;
        if (type is not null && type.IsArray && _hasParams && parameter == _parameters[^1])
        {
            type = type.GetElementType();
        }

        type = type is null ? null : Nullable.GetUnderlyingType(type) ?? type;
        if (type == typeof(bool))
        {
            return ["off", "on"];
        }

        return type is { IsEnum: true }
            ? Enum.GetNames(type).Select(n => n.ToLowerInvariant())
            : [];
    }

    private bool TryConvert(
        string text,
        ParameterInfo parameter,
        Type type,
        out object? value,
        out DebugCommandResult error
    )
    {
        error = DebugCommandResult.Ok();
        if (DebugArguments.TryConvert(text, type, out value))
        {
            return true;
        }

        error = DebugCommandResult.Error(
            $"'{text}' is not valid for {parameter.Name} ({DebugArguments.DescribeType(type)}). Usage: {Usage}"
        );
        return false;
    }

    private static object? Missing(ParameterInfo parameter)
    {
        return parameter.ParameterType.IsValueType
            ? Activator.CreateInstance(parameter.ParameterType)
            : null;
    }

    private string DescribeParameter(ParameterInfo parameter)
    {
        var name = parameter.Name ?? "arg";
        if (_hasParams && parameter == _parameters[^1])
        {
            return $"[{name}...]";
        }

        return parameter.IsOptional ? $"[{name}]" : $"<{name}>";
    }
}
