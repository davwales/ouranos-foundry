#nullable enable

using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// Set-up for an <see cref="ISaveable"/> node created in code.
/// </summary>
public static class SaveableExtensions
{
    /// <summary>
    /// Sets the exported <c>SaveKey</c> of a spawned node. Call it before the node enters the
    /// tree, where a save manager may look its saved state up.
    /// </summary>
    public static void SetSaveKey<T>(this T node, string key)
        where T : Node, ISaveable
    {
        node.Set(nameof(ISaveable.SaveKey), key);
        if (node.SaveKey != key)
        {
            GD.PushError($"{node.GetType().Name} '{node.Name}': its SaveKey can't be set.");
        }
    }
}
