#nullable enable

using Godot;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.Interaction.Types;
using Range = Godot.Range;

namespace Ouranos.Foundry.Features.Interaction.Nodes;

/// <summary>
/// Shows what the interactor's focus does and the input that does it, e.g. "[E] Open",
/// with a bar while a hold is in progress. Hidden without a focus. With no <c>Label</c> it
/// builds its own layout and docks to the bottom of the screen.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class InteractionPrompt : Control
{
    /// <summary>The <c>Interactor2D</c> or <c>Interactor3D</c> to show.</summary>
    [Export]
    public Node? Target { get; private set; }

    /// <summary>Your own label for the text. Unset, one is created.</summary>
    [Export]
    public Label? Label { get; private set; }

    /// <summary>Your own bar (0 to 1) for hold progress. Unset, one is created with the label.</summary>
    [Export]
    public Range? HoldBar { get; private set; }

    public override void _Ready()
    {
        if (Label is null)
        {
            BuildDefaultLayout();
        }

        MonitorInteractor(Target);
    }

    public override void _Process(double delta)
    {
        Refresh();
    }

    /// <summary>
    /// Shows <paramref name="interactor"/> (an <c>Interactor2D</c> or <c>Interactor3D</c>)
    /// from now on, or nothing when null. Call it when the player spawns after the HUD.
    /// </summary>
    public void MonitorInteractor(Node? interactor)
    {
        if (interactor is not null and not IInteractor)
        {
            GD.PushError($"InteractionPrompt '{Name}': {interactor.Name} is not an interactor.");
            interactor = null;
        }

        Target = interactor;
        Refresh();
    }

    /// <summary>
    /// The text for a focus. <paramref name="binding"/> is the first input bound to the
    /// interact action ("E", "Left Mouse Button"), or empty when there is none. Override to
    /// restyle it or show button glyphs. The default translates the prompt.
    /// </summary>
    protected virtual string FormatPrompt(string binding, string prompt)
    {
        return binding.Length > 0 ? $"[{binding}] {Tr(prompt)}" : Tr(prompt);
    }

    private void Refresh()
    {
        var interactor = IsInstanceValid(Target) ? Target as IInteractor : null;
        var focus = interactor?.Focused;
        Visible = focus is not null;
        if (interactor is null || focus is null)
        {
            return;
        }

        Label?.Text = FormatPrompt(GetBindingText(interactor.InteractAction), focus.Prompt);
        if (HoldBar is not null)
        {
            HoldBar.Value = interactor.HoldProgress;
            HoldBar.Modulate = focus.HoldDuration > 0 ? Colors.White : Colors.Transparent;
        }
    }

    private static string GetBindingText(StringName action)
    {
        if (!InputActions.Exists(action))
        {
            return "";
        }

        var events = InputMap.ActionGetEvents(action);
        if (events.Count == 0)
        {
            return "";
        }

        if (events[0] is InputEventKey key)
        {
            // A physical key is named by what the player's keyboard layout prints on it.
            var keycode =
                key.Keycode != Key.None
                    ? key.Keycode
                    : DisplayServer.KeyboardGetKeycodeFromPhysical(key.PhysicalKeycode);
            return OS.GetKeycodeString(keycode);
        }

        // "Joypad Button 0 (Bottom Action, Sony Cross, Xbox A, …)" → "Joypad Button 0".
        var text = events[0].AsText();
        var detail = text.IndexOf(" (", System.StringComparison.Ordinal);
        return detail > 0 ? text[..detail] : text;
    }

    private void BuildDefaultLayout()
    {
        var box = new VBoxContainer();
        Label = new Label { HorizontalAlignment = HorizontalAlignment.Center };
        box.AddChild(Label);
        if (HoldBar is null)
        {
            HoldBar = new ProgressBar
            {
                MaxValue = 1,
                Step = 0.001,
                ShowPercentage = false,
                CustomMinimumSize = new Vector2(120, 6),
            };
            box.AddChild(HoldBar);
        }

        AddChild(box);
        box.SetAnchorsAndOffsetsPreset(LayoutPreset.Center, LayoutPresetMode.Minsize);
        box.GrowHorizontal = GrowDirection.Both;
        if (ControlPlacement.IsUnplaced(this))
        {
            SetAnchorsAndOffsetsPreset(LayoutPreset.CenterBottom, LayoutPresetMode.Minsize, 48);
        }
    }
}
