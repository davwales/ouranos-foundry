#nullable enable

using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.Dialogue.Resources;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Features.Dialogue.Nodes;

/// <summary>
/// Shows a <c>DialogueRunner</c>'s lines with a typewriter effect, the speaker's name and
/// portrait, and its choices as buttons. The advance input (or a click on the box) finishes
/// the typing, then moves on; number keys pick choices. Builds a default layout unless you
/// assign your own nodes, and docks itself to the bottom of the screen when it isn't in a
/// container and has no size.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class DialogueBox : PanelContainer
{
    [Export]
    public DialogueRunner? Target { get; private set; }

    /// <summary>Typewriter speed. 0 shows each line at once.</summary>
    [Export(PropertyHint.Range, "0,200,1,or_greater")]
    public float CharactersPerSecond { get; private set; } = 40f;

    /// <summary>Seconds a fully shown line stays before advancing by itself. 0: wait for input.</summary>
    [Export(PropertyHint.Range, "0,10,0.1,or_greater")]
    public float AutoAdvanceDelay { get; private set; }

    [Export]
    public StringName AdvanceAction { get; private set; } = "ui_accept";

    /// <summary>Hide the box while no dialogue is running.</summary>
    [Export]
    public bool HideWhenIdle { get; private set; } = true;

    [ExportGroup("Custom Layout")]
    [Export]
    public RichTextLabel? TextLabel { get; private set; }

    [Export]
    public Label? NameLabel { get; private set; }

    [Export]
    public TextureRect? Portrait { get; private set; }

    /// <summary>Receives a button per choice, e.g. a <c>VBoxContainer</c>.</summary>
    [Export]
    public Container? ChoiceContainer { get; private set; }

    /// <summary>The line's text is fully shown.</summary>
    [Signal]
    public delegate void TypingFinishedEventHandler();

    private DialogueRunner? _runner;
    private float _revealed;
    private float _autoAdvanceLeft = -1f;

    /// <summary>True while the typewriter is still revealing the line.</summary>
    public bool IsTyping { get; private set; }

    public override void _Ready()
    {
        var isUnplaced = ControlPlacement.IsUnplaced(this);
        BuildDefaultLayout();
        if (isUnplaced)
        {
            CustomMinimumSize = CustomMinimumSize with { Y = Mathf.Max(CustomMinimumSize.Y, 140) };
            SetAnchorsAndOffsetsPreset(LayoutPreset.BottomWide, LayoutPresetMode.Minsize, 16);
            GrowVertical = GrowDirection.Begin; // Choices make it taller, upwards.
        }

        MonitorRunner(Target);
    }

    public override void _EnterTree()
    {
        if (IsNodeReady())
        {
            MonitorRunner(Target);
        }
    }

    public override void _ExitTree()
    {
        Disconnect();
    }

    /// <summary>Shows <paramref name="runner"/>'s dialogue, or nothing when null.</summary>
    public void MonitorRunner(DialogueRunner? runner)
    {
        Disconnect();
        Target = runner;
        _runner = runner;
        if (runner is not null)
        {
            runner.DialogueStarted += OnDialogueStarted;
            runner.LineStarted += OnLineStarted;
            runner.ChoicesPresented += OnChoicesPresented;
            runner.DialogueEnded += OnDialogueEnded;
        }

        ClearChoices();
        if (runner?.CurrentLine is { } line)
        {
            ShowLine(line, runner.GetCharacter(line.Speaker));
        }

        if (runner?.CurrentChoices.Count > 0)
        {
            ShowChoices();
        }

        UpdateVisibility();
    }

    /// <summary>Finishes the typewriter, or advances when the line is fully shown.</summary>
    public void Advance()
    {
        if (IsTyping)
        {
            FinishTyping();
        }
        else
        {
            _runner?.Advance();
        }
    }

    public void FinishTyping()
    {
        if (TextLabel is not null)
        {
            TextLabel.VisibleCharacters = -1;
        }

        if (!IsTyping)
        {
            return;
        }

        IsTyping = false;
        if (AutoAdvanceDelay > 0 && _runner?.CurrentLine is not null)
        {
            _autoAdvanceLeft = AutoAdvanceDelay;
        }

        EmitSignal(SignalName.TypingFinished);
    }

    public override void _Process(double delta)
    {
        if (IsTyping && TextLabel is not null)
        {
            _revealed += (float)delta * CharactersPerSecond;
            TextLabel.VisibleCharacters = (int)_revealed;
            if (_revealed >= TextLabel.GetTotalCharacterCount())
            {
                FinishTyping();
            }
        }
        else if (_autoAdvanceLeft > 0)
        {
            _autoAdvanceLeft -= (float)delta;
            if (_autoAdvanceLeft <= 0)
            {
                _runner?.Advance();
            }
        }
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        if (_runner is not { IsRunning: true } || !IsVisibleInTree())
        {
            return;
        }

        if (_runner.CurrentChoices.Count > 0)
        {
            if (
                @event is InputEventKey { Pressed: true, Echo: false } key
                && key.Keycode is >= Key.Key1 and <= Key.Key9
            )
            {
                var index = (int)(key.Keycode - Key.Key1);
                if (
                    index < _runner.CurrentChoices.Count
                    && _runner.CurrentChoices[index].IsAvailable
                )
                {
                    GetViewport().SetInputAsHandled();
                    _runner.Choose(index);
                }
            }

            return;
        }

        if (
            InputActions.Exists(AdvanceAction)
            && @event.IsActionPressed(AdvanceAction, allowEcho: false)
        )
        {
            GetViewport().SetInputAsHandled();
            Advance();
        }
    }

    public override void _GuiInput(InputEvent @event)
    {
        if (
            @event is InputEventMouseButton { Pressed: true, ButtonIndex: MouseButton.Left }
            && _runner?.CurrentChoices.Count == 0
        )
        {
            AcceptEvent();
            Advance();
        }
    }

    /// <summary>Shows a line: the speaker's name and portrait, then starts the typewriter.</summary>
    protected virtual void ShowLine(DialogueLine line, DialogueCharacter? character)
    {
        _autoAdvanceLeft = -1f;
        if (NameLabel is not null)
        {
            NameLabel.Text = character is { DisplayName.Length: > 0 }
                ? Tr(character.DisplayName)
                : line.Speaker;
            NameLabel.Visible = NameLabel.Text.Length > 0;
            if (character is not null)
            {
                NameLabel.AddThemeColorOverride("font_color", character.NameColor);
            }
            else
            {
                NameLabel.RemoveThemeColorOverride("font_color");
            }
        }

        if (Portrait is not null)
        {
            Portrait.Texture = GetPortrait(line, character);
            Portrait.Visible = Portrait.Texture is not null;
        }

        if (TextLabel is null)
        {
            return;
        }

        TextLabel.Text = line.Text;
        _revealed = 0f;
        IsTyping = true;
        if (CharactersPerSecond <= 0)
        {
            FinishTyping();
        }
        else
        {
            TextLabel.VisibleCharacters = 0;
        }
    }

    /// <summary>
    /// The portrait for a line. Override to pick one by tag, e.g. <c>#angry</c>.
    /// </summary>
    protected virtual Texture2D? GetPortrait(DialogueLine line, DialogueCharacter? character)
    {
        return character?.Portrait;
    }

    /// <summary>Creates the button for one choice. Override to style it or add an icon.</summary>
    protected virtual Button CreateChoiceButton(DialogueChoice choice, int index)
    {
        return new Button
        {
            Text = index < 9 ? $"{index + 1}. {choice.Text}" : choice.Text,
            Disabled = !choice.IsAvailable,
            Alignment = HorizontalAlignment.Left,
        };
    }

    private void ShowChoices()
    {
        FinishTyping();
        ClearChoices();
        if (_runner is null || ChoiceContainer is null)
        {
            return;
        }

        var choices = _runner.CurrentChoices;
        for (var i = 0; i < choices.Count; i++)
        {
            var index = i;
            var button = CreateChoiceButton(choices[i], i);
            button.Pressed += () => _runner?.Choose(index);
            ChoiceContainer.AddChild(button);
        }

        Callable.From(FocusFirstChoice).CallDeferred();
    }

    // Deferred, so the buttons are in the tree and laid out.
    private void FocusFirstChoice()
    {
        if (IsInsideTree() && ChoiceContainer is not null)
        {
            ChoiceContainer
                .GetChildren()
                .OfType<Button>()
                .FirstOrDefault(button => !button.Disabled && button.IsVisibleInTree())
                ?.GrabFocus();
        }
    }

    private void ClearChoices()
    {
        if (ChoiceContainer is null)
        {
            return;
        }

        foreach (var child in ChoiceContainer.GetChildren())
        {
            ChoiceContainer.RemoveChild(child);
            child.QueueFree();
        }
    }

    private void UpdateVisibility()
    {
        if (HideWhenIdle)
        {
            Visible = _runner?.IsRunning == true;
        }
    }

    private void OnDialogueStarted(string node)
    {
        UpdateVisibility();
    }

    private void OnLineStarted(string speaker, string text, string[] tags)
    {
        ClearChoices();
        if (_runner?.CurrentLine is { } line)
        {
            ShowLine(line, _runner.GetCharacter(line.Speaker));
        }
    }

    private void OnChoicesPresented(string[] choices, Godot.Collections.Array<bool> available)
    {
        ShowChoices();
    }

    private void OnDialogueEnded()
    {
        IsTyping = false;
        _autoAdvanceLeft = -1f;
        ClearChoices();
        UpdateVisibility();
    }

    private void Disconnect()
    {
        if (_runner is null)
        {
            return;
        }

        if (IsInstanceValid(_runner))
        {
            _runner.DialogueStarted -= OnDialogueStarted;
            _runner.LineStarted -= OnLineStarted;
            _runner.ChoicesPresented -= OnChoicesPresented;
            _runner.DialogueEnded -= OnDialogueEnded;
        }

        _runner = null;
    }

    private void BuildDefaultLayout()
    {
        if (TextLabel is not null)
        {
            return;
        }

        var margin = new MarginContainer { Name = "Margin" };
        foreach (var side in new[] { "left", "top", "right", "bottom" })
        {
            margin.AddThemeConstantOverride($"margin_{side}", 12);
        }

        var row = new HBoxContainer { Name = "Row" };
        row.AddThemeConstantOverride("separation", 12);
        Portrait ??= new TextureRect
        {
            Name = "Portrait",
            CustomMinimumSize = new Vector2(96, 96),
            ExpandMode = TextureRect.ExpandModeEnum.IgnoreSize,
            StretchMode = TextureRect.StretchModeEnum.KeepAspectCentered,
            Visible = false,
        };
        var column = new VBoxContainer
        {
            Name = "Column",
            SizeFlagsHorizontal = SizeFlags.ExpandFill,
        };
        NameLabel ??= new Label { Name = "Name", Visible = false };
        TextLabel = new RichTextLabel
        {
            Name = "Text",
            BbcodeEnabled = true,
            FitContent = true,
            ScrollActive = false,
            MouseFilter = MouseFilterEnum.Pass,
            SizeFlagsVertical = SizeFlags.ExpandFill,
            CustomMinimumSize = new Vector2(0, 48),
        };
        ChoiceContainer ??= new VBoxContainer { Name = "Choices" };

        AddChild(margin);
        margin.AddChild(row);
        if (Portrait.GetParent() is null)
        {
            row.AddChild(Portrait);
        }

        row.AddChild(column);
        foreach (var control in new Control[] { NameLabel, TextLabel, ChoiceContainer })
        {
            if (control.GetParent() is null)
            {
                column.AddChild(control);
            }
        }
    }
}
