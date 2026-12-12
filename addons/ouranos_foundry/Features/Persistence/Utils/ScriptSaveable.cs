#nullable enable

using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Features.Persistence.Utils;

/// <summary>
/// A node saved through its <c>save()</c> and <c>load(data)</c> script methods instead of
/// <c>ISaveable</c>, e.g. one written in GDScript.
/// </summary>
internal sealed class ScriptSaveable(Node node) : ISaveable
{
    private const string SaveMethod = "save";
    private const string LoadMethod = "load";
    private const string KeyProperty = "save_key";

    // The node's save_key when it has one, else its path.
    public string SaveKey =>
        node.Get(KeyProperty).AsString() is { Length: > 0 } key ? key
        : node.IsInsideTree() ? node.GetPath()
        : "";

    /// <summary>
    /// The node itself when it is an <c>ISaveable</c>, an adapter when it has the two script
    /// methods, else null.
    /// </summary>
    public static ISaveable? From(Node node)
    {
        return node as ISaveable
            ?? (
                node.HasMethod(SaveMethod) && node.HasMethod(LoadMethod)
                    ? new ScriptSaveable(node)
                    : null
            );
    }

    public Godot.Collections.Dictionary<string, Variant> Save()
    {
        return SaveFile.ToStringDictionary(node.Call(SaveMethod), $"{node.Name}.{SaveMethod}()");
    }

    public void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        node.Call(LoadMethod, data);
    }
}
