#nullable enable

using Godot;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>Where debug-only nodes ask whether this is a debug build.</summary>
internal static class DebugBuild
{
    /// <summary>Set by tests to stand in for a release (false) or debug (true) build.</summary>
    public static bool? Override { get; set; }

    public static bool IsDebug => Override ?? OS.IsDebugBuild();
}
