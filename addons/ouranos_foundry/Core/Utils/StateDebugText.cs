#nullable enable

using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// What <see cref="StateDebugLabel"/> and <see cref="StateDebugLabel3D"/> share.
/// </summary>
internal sealed class StateDebugText
{
    /// <summary>The debug command that shows or hides every state label.</summary>
    public const string ToggleName = "state_labels";

    // Label is a CanvasItem and Label3D a Node3D: they have no base class in common, but
    // both have these properties.
    private static readonly StringName VisibleProperty = "visible";
    private static readonly StringName TextProperty = "text";

    private readonly StateMachineConnection _connection = new();

    /// <summary>
    /// For <c>_EnterTree</c>: hides a disabled label; otherwise registers the toggle and,
    /// when the label is re-entering the tree, reconnects to <paramref name="machine"/>.
    /// </summary>
    public void EnterTree(Node label, bool enabled, StateMachine? machine, string prefix)
    {
        if (!enabled)
        {
            label.Set(VisibleProperty, false);
            return;
        }

        DebugCommands.RegisterToggle(
            label,
            ToggleName,
            "Show or hide the state machine debug labels.",
            visible => label.Set(VisibleProperty, visible),
            label.Get(VisibleProperty).AsBool()
        );
        if (label.IsNodeReady())
        {
            Monitor(label, machine, prefix);
        }
    }

    /// <summary>Shows <paramref name="machine"/>'s state on the label from now on.</summary>
    public void Monitor(Node label, StateMachine? machine, string prefix)
    {
        _connection.Monitor(machine, state => label.Set(TextProperty, Format(prefix, state)));
    }

    public void Disconnect()
    {
        _connection.Disconnect();
    }

    private static string Format(string prefix, StringName state)
    {
        var name = state.ToString();
        return prefix + (name.Length == 0 ? "(none)" : name);
    }
}
