#nullable enable

using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// Reads for the dictionary an <see cref="ISaveable"/> gets back in <c>Load</c>.
/// </summary>
public static class SaveDataExtensions
{
    /// <summary>
    /// The dictionary saved under <paramref name="key"/>, or an empty one when the save
    /// doesn't have the key, e.g. because it's from an older version of the game.
    /// </summary>
    public static Godot.Collections.Dictionary<string, TValue> GetDictionary<
        [MustBeVariant] TValue
    >(this Godot.Collections.Dictionary<string, Variant> data, string key)
    {
        return data.TryGetValue(key, out var value)
            ? value.AsGodotDictionary<string, TValue>()
            : [];
    }
}
