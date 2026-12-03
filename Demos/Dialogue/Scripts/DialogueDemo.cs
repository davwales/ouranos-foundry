using Godot;
using Ouranos.Foundry.Features.Dialogue.Nodes;

namespace Ouranos.Foundry.Demos.Dialogue;

/// <summary>
/// A gate guard who lets you through for 10 gold. The script (guard.yarn) branches on
/// <c>$gold</c>, unlocks an option after a visit, and raises <c>open_gate</c> and
/// <c>shake</c> events that this script handles.
/// </summary>
public partial class DialogueDemo : Control
{
    [Export]
    public DialogueRunner? Runner { get; private set; }

    [Export]
    public Button? TalkButton { get; private set; }

    [Export]
    public Button? GoldButton { get; private set; }

    [Export]
    public Button? ResetButton { get; private set; }

    [Export]
    public Label? StateLabel { get; private set; }

    [Export]
    public ColorRect? Guard { get; private set; }

    [Export]
    public ColorRect? Gate { get; private set; }

    public override void _Ready()
    {
        if (Runner is null)
        {
            GD.PushError("DialogueDemo: Runner is not assigned.");
            return;
        }

        Runner.EventTriggered += OnEventTriggered;
        Runner.VariableChanged += OnVariableChanged;
        Runner.DialogueStarted += OnDialogueStarted;
        Runner.NodeStarted += OnNodeStarted;
        Runner.DialogueEnded += OnDialogueEnded;
        TalkButton?.Pressed += OnTalkPressed;
        GoldButton?.Pressed += OnGoldPressed;
        ResetButton?.Pressed += OnResetPressed;
        Runner.SetVariable("gold", 0);
        UpdateState();
    }

    public override void _ExitTree()
    {
        if (Runner is not null)
        {
            Runner.EventTriggered -= OnEventTriggered;
            Runner.VariableChanged -= OnVariableChanged;
            Runner.DialogueStarted -= OnDialogueStarted;
            Runner.NodeStarted -= OnNodeStarted;
            Runner.DialogueEnded -= OnDialogueEnded;
        }

        TalkButton?.Pressed -= OnTalkPressed;
        GoldButton?.Pressed -= OnGoldPressed;
        ResetButton?.Pressed -= OnResetPressed;
    }

    private void OnTalkPressed()
    {
        Runner?.Start();
    }

    private void OnGoldPressed()
    {
        Runner?.SetVariable("gold", Runner.GetVariable("gold").AsInt32() + 5);
    }

    private void OnResetPressed()
    {
        Runner?.Stop();
        Runner?.ClearState();
        Runner?.SetVariable("gold", 0);
        Gate?.Color = new Color(0.45f, 0.25f, 0.1f);
        UpdateState();
    }

    private void OnEventTriggered(string name, string[] args)
    {
        switch (name)
        {
            case "open_gate":
                Gate?.CreateTween().TweenProperty(Gate, "color", new Color(0.2f, 0.7f, 0.3f), 0.5);
                break;
            case "shake" when Guard is not null:
                var origin = Guard.Position;
                var tween = Guard.CreateTween();
                for (var i = 0; i < 4; i++)
                {
                    tween.TweenProperty(
                        Guard,
                        "position",
                        origin + new Vector2(i % 2 == 0 ? 8 : -8, 0),
                        0.05
                    );
                }

                tween.TweenProperty(Guard, "position", origin, 0.05);
                break;
            default:
                GD.PushWarning($"DialogueDemo: unhandled event '{name}'.");
                break;
        }
    }

    private void OnVariableChanged(string name, Variant value)
    {
        UpdateState();
    }

    private void OnNodeStarted(string node)
    {
        UpdateState();
    }

    private void OnDialogueStarted(string node)
    {
        // A focused button would take the advance key before the dialogue box sees it.
        GetViewport().GuiReleaseFocus();
        TalkButton?.Disabled = true;
    }

    private void OnDialogueEnded()
    {
        TalkButton?.Disabled = false;
        TalkButton?.GrabFocus();
        UpdateState();
    }

    private void UpdateState()
    {
        if (StateLabel is null || Runner is null)
        {
            return;
        }

        var gateOpen = Runner.GetVariable("gate_open");
        StateLabel.Text =
            $"$gold = {Runner.GetVariable("gold")}\n"
            + $"$gate_open = {(gateOpen.VariantType == Variant.Type.Nil ? "(not declared yet)" : gateOpen)}\n"
            + $"visited(\"Toll\") = {Runner.GetVisitCount("Toll") > 0}";
    }
}
