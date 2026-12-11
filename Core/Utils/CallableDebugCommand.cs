#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// A command that calls a Godot <see cref="Callable"/>, e.g. a GDScript function, passing each
/// word as an int, float or bool when it parses as one and a string otherwise.
/// </summary>
internal sealed class CallableDebugCommand(string name, string description, Callable callable)
    : DebugCommand(name, description)
{
    public override GodotObject? Target => callable.Target;

    public override string Usage => $"{Name} [args...]";

    public override DebugCommandResult Invoke(IReadOnlyList<string> args)
    {
        var result = callable.Call([.. args.Select(ToVariant)]);
        return DebugCommandResult.Ok(
            result.VariantType == Variant.Type.Nil ? "" : result.ToString()
        );
    }

    private static Variant ToVariant(string text)
    {
        if (DebugArguments.TryConvert(text, typeof(long), out var value) && value is long integer)
        {
            return integer;
        }

        if (DebugArguments.TryConvert(text, typeof(double), out value) && value is double real)
        {
            return real;
        }

        return text.ToLowerInvariant() switch
        {
            "true" => true,
            "false" => false,
            _ => text,
        };
    }
}
