#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.SceneFlow.Utils;

/// <summary>Compares scene paths whether they're written as <c>res://</c> paths or UIDs.</summary>
public static class ScenePaths
{
    /// <summary>
    /// Turns a <c>uid://</c> path into its <c>res://</c> path. Other paths, and UIDs Godot
    /// doesn't know, are returned unchanged.
    /// </summary>
    public static string Normalize(string? path)
    {
        if (string.IsNullOrEmpty(path))
        {
            return "";
        }

        if (!path.StartsWith("uid://"))
        {
            return path;
        }

        var id = ResourceUid.TextToId(path);
        return id != ResourceUid.InvalidId && ResourceUid.HasId(id)
            ? ResourceUid.GetIdPath(id)
            : path;
    }

    /// <summary>True when both name the same scene. Empty paths never match.</summary>
    public static bool AreSame(string? a, string? b)
    {
        var left = Normalize(a);
        return left.Length > 0 && left == Normalize(b);
    }

    /// <summary>The project's main scene (<c>application/run/main_scene</c>), or empty.</summary>
    public static string MainScene()
    {
        return Normalize(ProjectSettings.GetSetting("application/run/main_scene").AsString());
    }
}
