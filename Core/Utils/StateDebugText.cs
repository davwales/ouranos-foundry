#nullable enable

using System;
using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Utils;

internal static class StateDebugText
{
    /// <summary>The debug command that shows or hides every state label.</summary>
    public const string ToggleName = "state_labels";

    public static void RegisterToggle(Node label, Action<bool> setVisible, bool visible)
    {
        DebugCommands.RegisterToggle(
            label,
            ToggleName,
            "Show or hide the state machine debug labels.",
            setVisible,
            visible
        );
    }

    public static string Format(string prefix, StringName state)
    {
        var name = state.ToString();
        return prefix + (name.Length == 0 ? "(none)" : name);
    }
}
