#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Features.Persistence.Utils;

/// <summary>
/// Which saveables a save covers and the key each is stored under: the ones registered by
/// hand, plus the nodes of a group.
/// </summary>
internal sealed class SaveableSet
{
    private readonly List<ISaveable> _registered = [];

    public void Register(ISaveable saveable)
    {
        if (!_registered.Contains(saveable))
        {
            _registered.Add(saveable);
        }
    }

    public void Unregister(ISaveable saveable)
    {
        _registered.Remove(saveable);
    }

    /// <summary>
    /// Registered saveables first, then the nodes of <paramref name="group"/> in tree order
    /// (none when <paramref name="tree"/> is null or the group is empty). Skips duplicate keys.
    /// </summary>
    public List<(string Key, ISaveable Saveable)> Collect(SceneTree? tree, string group)
    {
        var saveables = _registered.ToList();
        if (tree is not null && !string.IsNullOrEmpty(group))
        {
            foreach (var node in tree.GetNodesInGroup(group))
            {
                if (ScriptSaveable.From(node) is { } saveable)
                {
                    saveables.Add(saveable);
                }
                else
                {
                    GD.PushWarning(
                        $"SaveManager: {node.GetPath()} is in group '{group}' but is not an ISaveable and has no save() and load(data) methods."
                    );
                }
            }
        }

        var byKey = new Dictionary<string, ISaveable>();
        foreach (var saveable in saveables)
        {
            if (ResolveKey(saveable) is not { } key)
            {
                continue;
            }

            // Godot names a node "@Type@number" when it has no name or its name is taken.
            if (key.Contains("/@"))
            {
                GD.PushWarning(
                    $"SaveManager: {key} has a generated name, so another node may load its state. Set a unique Name before AddChild, or a SaveKey."
                );
            }

            if (!byKey.TryAdd(key, saveable) && !ReferenceEquals(byKey[key], saveable))
            {
                GD.PushError($"SaveManager: two saveables use the SaveKey '{key}'; skipping one.");
            }
        }

        return [.. byKey.Select(pair => (pair.Key, pair.Value))];
    }

    /// <summary>The saveable's SaveKey, or a node's path. Null, with an error, when it has neither.</summary>
    public static string? ResolveKey(ISaveable saveable)
    {
        if (saveable.SaveKey is { Length: > 0 } key)
        {
            return key;
        }

        if (saveable is Node node && node.IsInsideTree())
        {
            return node.GetPath();
        }

        GD.PushError($"SaveManager: {saveable} has no SaveKey and is not a node in the tree.");
        return null;
    }
}
