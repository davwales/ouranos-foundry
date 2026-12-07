#nullable enable

using Godot;
using Ouranos.Foundry.Features.Interaction.Types;

namespace Ouranos.Foundry.Features.Interaction.Nodes;

/// <summary>
/// An area an <see cref="Interactor3D"/> can focus and use: a door, a chest, an NPC. It
/// only reports the interaction: connect <c>Interacted</c> to whatever it does.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class Interactable3D : Area3D, IInteractable
{
    /// <summary>What using it does, e.g. "Open". Shown by <c>InteractionPrompt</c>.</summary>
    [Export]
    public string Prompt { get; private set; } = "Interact";

    /// <summary>Disabled, it can't be focused or used.</summary>
    [Export]
    public bool Enabled { get; private set; } = true;

    /// <summary>Among several candidates the highest priority is focused, then the nearest.</summary>
    [Export]
    public int FocusPriority { get; private set; }

    /// <summary>Seconds the interact action must be held to use it. 0: a press is enough.</summary>
    [Export]
    public double HoldDuration { get; private set; }

    [Signal]
    public delegate void InteractedEventHandler(Node interactor);

    [Signal]
    public delegate void FocusEnteredEventHandler(Node interactor);

    [Signal]
    public delegate void FocusExitedEventHandler(Node interactor);

    /// <summary>
    /// Whether <paramref name="interactor"/> may focus and use this. Override for a locked
    /// door, a shop that is closed at night or an NPC that only talks to some.
    /// </summary>
    public virtual bool CanInteract(Node interactor)
    {
        return true;
    }

    /// <summary>
    /// Called by an interactor to use this; also callable directly, e.g. by an AI. Returns
    /// false, and emits nothing, when disabled or <c>CanInteract</c> refuses.
    /// </summary>
    public virtual bool Interact(Node interactor)
    {
        if (!Enabled || !CanInteract(interactor))
        {
            return false;
        }

        EmitSignal(SignalName.Interacted, interactor);
        return true;
    }

    public void EnterFocus(Node interactor)
    {
        EmitSignal(SignalName.FocusEntered, interactor);
    }

    public void ExitFocus(Node interactor)
    {
        EmitSignal(SignalName.FocusExited, interactor);
    }

    public void SetEnabled(bool enabled)
    {
        Enabled = enabled;
    }

    public void SetPrompt(string prompt)
    {
        Prompt = prompt;
    }
}
