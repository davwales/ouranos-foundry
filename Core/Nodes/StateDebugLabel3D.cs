#nullable enable

using Godot;
using Ouranos.Foundry.Core.Utils;

namespace Ouranos.Foundry.Core.Nodes;

/// <summary>
/// A billboarded <see cref="Label3D"/> that shows a <see cref="StateMachine"/>'s current state.
/// The <c>state_labels</c> debug command shows or hides every state label. Hidden in release
/// builds unless <c>EnabledInRelease</c> is set.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class StateDebugLabel3D : Label3D
{
    [Export]
    public StateMachine? Machine { get; private set; }

    [Export]
    public string Prefix { get; private set; } = "State: ";

    /// <summary>Keep the label in release exports. Off by default, so players never see it.</summary>
    [Export]
    public bool EnabledInRelease { get; private set; }

    private readonly StateMachineConnection _connection = new();

    private bool IsEnabled => DebugBuild.IsDebug || EnabledInRelease;

    public StateDebugLabel3D()
    {
        Billboard = BaseMaterial3D.BillboardModeEnum.Enabled;
    }

    public override void _Ready()
    {
        if (IsEnabled)
        {
            MonitorStateMachine(Machine);
        }
    }

    public override void _EnterTree()
    {
        if (!IsEnabled)
        {
            Visible = false;
            return;
        }

        StateDebugText.RegisterToggle(this, visible => Visible = visible, Visible);
        if (IsNodeReady())
        {
            MonitorStateMachine(Machine);
        }
    }

    public override void _ExitTree()
    {
        _connection.Disconnect();
    }

    public void MonitorStateMachine(StateMachine? machine)
    {
        Machine = machine;
        _connection.Monitor(machine, OnStateChanged);
    }

    private void OnStateChanged(StringName state)
    {
        Text = StateDebugText.Format(Prefix, state);
    }
}
