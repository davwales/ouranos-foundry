#nullable enable

using Godot;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>Converts objects that may be null for <c>EmitSignal</c>.</summary>
public static class NullableVariant
{
    /// <summary>Signals carry a missing object as Nil, which handlers receive as null.</summary>
    public static Variant From(GodotObject? value)
    {
        if (value is null)
        {
            return default;
        }

        return value;
    }
}
