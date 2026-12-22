#nullable enable

using Godot;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>Converts objects that may be null for <c>EmitSignal</c>.</summary>
public static class NullableVariant
{
    /// <summary>
    /// Signals carry a missing object as Nil, which handlers receive as null. So does a freed
    /// one (the enemy behind a poison that outlived it), which can't be converted.
    /// </summary>
    public static Variant From(GodotObject? value)
    {
        if (!GodotObject.IsInstanceValid(value))
        {
            return default;
        }

        return value;
    }
}
