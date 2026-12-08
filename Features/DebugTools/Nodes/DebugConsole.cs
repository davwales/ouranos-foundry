#nullable enable

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.DebugTools.Utils;

namespace Ouranos.Foundry.Features.DebugTools.Nodes;

/// <summary>
/// An in-game command console for every <see cref="DebugCommands"/> command: toggle it with
/// <c>ToggleKey</c> (backtick by default), type a command, Enter runs it. Up/Down walk the
/// history and Tab completes. Use it as an autoload. It uses a child
/// <see cref="DebugOverlay"/> or creates one. In release builds, unless
/// <c>EnabledInRelease</c> is set, it and the overlay stay in the tree hidden and inert, so
/// game code can keep calling them.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class DebugConsole : CanvasLayer
{
    /// <summary>Opens and closes the console. Matched by physical key, so it's layout-independent.</summary>
    [Export]
    public Key ToggleKey { get; private set; } = Key.Quoteleft;

    /// <summary>An input action that also opens and closes the console. Optional.</summary>
    [Export]
    public StringName ToggleAction { get; private set; } = "";

    /// <summary>Keep the console in release exports. Off by default, so players never see it.</summary>
    [Export]
    public bool EnabledInRelease { get; private set; }

    /// <summary>Pause the scene tree while the console is open.</summary>
    [Export]
    public bool PauseWhileOpen { get; private set; }

    /// <summary>The console's height, as a fraction of the screen.</summary>
    [Export(PropertyHint.Range, "0.1,1,0.05")]
    public float Height { get; private set; } = 0.4f;

    [Export]
    public int MaxHistory { get; private set; } = 50;

    /// <summary>Older output lines are dropped past this many.</summary>
    [Export]
    public int MaxLines { get; private set; } = 500;

    /// <summary>Emitted when the console opens or closes, e.g. to suspend player input.</summary>
    [Signal]
    public delegate void ToggledEventHandler(bool open);

    private static readonly Color ErrorColor = new(1f, 0.45f, 0.4f);
    private static readonly Color EchoColor = new(0.6f, 0.6f, 0.65f);

    private readonly List<string> _lines = [];
    private readonly List<string> _rendered = [];
    private CommandHistory _history = new();
    private IDisposable? _attributed;
    private Control? _previousFocus;
    private bool _pausedTree;

    public bool IsOpen { get; private set; }

    /// <summary>
    /// False in a release build without <c>EnabledInRelease</c>. The console then never opens,
    /// runs no commands and builds no UI, and its methods do nothing.
    /// </summary>
    public bool IsEnabled => DebugBuild.IsDebug || EnabledInRelease;

    /// <summary>The panel holding the output and the input line. Restyle it from a subclass.</summary>
    protected PanelContainer? Panel { get; private set; }

    protected RichTextLabel? Output { get; private set; }

    protected LineEdit? Input { get; private set; }

    /// <summary>The overlay: a child <see cref="DebugOverlay"/>, or one the console created.</summary>
    public DebugOverlay? Overlay { get; private set; }

    /// <summary>The output so far, as plain text, one entry per printed line.</summary>
    public IReadOnlyList<string> Lines => _lines;

    public IReadOnlyList<string> History => _history.Lines;

    public override void _Ready()
    {
        Overlay = GetChildren().OfType<DebugOverlay>().FirstOrDefault();
        if (Overlay is null)
        {
            Overlay = new DebugOverlay { Name = "Overlay" };
            AddChild(Overlay);
        }

        if (!IsEnabled)
        {
            Visible = false;
            SetProcessInput(false);
            return;
        }

        Layer = 128;
        ProcessMode = ProcessModeEnum.Always;
        _history = new CommandHistory(MaxHistory);

        BuildUi();
        MoveChild(Overlay, -1);
        ConnectInput();
        SetOpen(false);
        RegisterCommands();
        _attributed = DebugCommands.RegisterAttributed(GetType().Assembly);
    }

    public override void _EnterTree()
    {
        if (IsNodeReady() && IsEnabled)
        {
            RegisterCommands();
            ConnectInput();
        }
    }

    public override void _ExitTree()
    {
        if (Input is not null)
        {
            Input.TextSubmitted -= Submit;
            Input.GuiInput -= OnInputGuiInput;
        }

        if (IsOpen)
        {
            SetOpen(false);
        }
    }

    public override void _Notification(int what)
    {
        if (what == NotificationPredelete)
        {
            _attributed?.Dispose();
        }
    }

    public override void _Input(InputEvent inputEvent)
    {
        if (IsToggleEvent(inputEvent))
        {
            Toggle();
            GetViewport().SetInputAsHandled();
        }
        else if (IsOpen && inputEvent.IsActionPressed("ui_cancel"))
        {
            Close();
            GetViewport().SetInputAsHandled();
        }
    }

    public void Open()
    {
        if (!IsOpen)
        {
            SetOpen(true);
        }
    }

    public void Close()
    {
        if (IsOpen)
        {
            SetOpen(false);
        }
    }

    public void Toggle()
    {
        SetOpen(!IsOpen);
    }

    /// <summary>Runs a line as if it were typed, echoing it and its output.</summary>
    public void Submit(string line)
    {
        line = line.Trim();
        Input?.Clear();
        if (line.Length == 0 || !IsEnabled)
        {
            return;
        }

        _history.Add(line);
        Print($"> {line}", EchoColor);
        var result = DebugCommands.Execute(line);
        if (!result.Success)
        {
            PrintError(result.Output);
        }
        else if (result.Output.Length > 0)
        {
            Print(result.Output);
        }
    }

    /// <summary>
    /// Completes the input line: a single match is filled in, several are filled up to what
    /// they share and, if that adds nothing, listed.
    /// </summary>
    public void AutoComplete()
    {
        if (Input is null)
        {
            return;
        }

        var text = Input.Text;
        var candidates = DebugCommands.Complete(text);
        if (candidates.Count == 1)
        {
            SetInputText(candidates[0] + " ");
            return;
        }

        if (candidates.Count == 0)
        {
            return;
        }

        var shared = CommonPrefix(candidates);
        if (shared.Length > text.Length)
        {
            SetInputText(shared);
            return;
        }

        Print(string.Join("  ", candidates.Select(candidate => candidate.Split(' ')[^1])));
    }

    /// <summary>Shows the previous (Up) or next (Down) history line in the input.</summary>
    public void ShowHistory(bool previous)
    {
        if (Input is null)
        {
            return;
        }

        var line = previous ? _history.Previous(Input.Text) : _history.Next();
        if (line is not null)
        {
            SetInputText(line);
        }
    }

    public void Print(string text)
    {
        Print(text, null);
    }

    public void PrintError(string text)
    {
        Print(text, ErrorColor);
    }

    public void Clear()
    {
        _lines.Clear();
        _rendered.Clear();
        Output?.Clear();
    }

    /// <summary>
    /// Adds a command that calls <paramref name="handler"/>, for GDScript:
    /// <c>Console.Register("spawn", "Spawn an enemy", spawn)</c>. Arguments arrive as ints,
    /// floats, bools or strings. C# calls <c>DebugCommands.Register</c> directly.
    /// </summary>
    public void Register(string name, string description, Callable handler)
    {
        DebugCommands.Register(name, description, handler);
    }

    internal static Font CreateMonospaceFont()
    {
        return new SystemFont
        {
            FontNames = ["monospace", "Consolas", "Menlo", "DejaVu Sans Mono", "Courier New"],
        };
    }

    /// <summary>
    /// Creates <c>Panel</c>, <c>Output</c> and <c>Input</c>. Override to build another
    /// layout; keep the three properties set.
    /// </summary>
    protected virtual void BuildUi()
    {
        Panel = new PanelContainer { Name = "Panel" };
        Panel.SetAnchorsPreset(Control.LayoutPreset.TopWide);
        Panel.AnchorBottom = Height;
        Panel.AddThemeStyleboxOverride(
            "panel",
            new StyleBoxFlat
            {
                BgColor = new Color(0.04f, 0.04f, 0.06f, 0.92f),
                ContentMarginLeft = 8,
                ContentMarginRight = 8,
                ContentMarginTop = 6,
                ContentMarginBottom = 6,
            }
        );

        var font = CreateMonospaceFont();
        Output = new RichTextLabel
        {
            Name = "Output",
            BbcodeEnabled = true,
            ScrollFollowing = true,
            SelectionEnabled = true,
            FocusMode = Control.FocusModeEnum.None,
            SizeFlagsVertical = Control.SizeFlags.ExpandFill,
        };
        Output.AddThemeFontOverride("normal_font", font);
        Output.AddThemeFontSizeOverride("normal_font_size", 14);

        Input = new LineEdit
        {
            Name = "Input",
            PlaceholderText = "Type 'help' for commands",
            KeepEditingOnTextSubmit = true,
            CaretBlink = true,
        };
        Input.AddThemeFontOverride("font", font);
        Input.AddThemeFontSizeOverride("font_size", 14);

        var column = new VBoxContainer();
        column.AddChild(Output);
        column.AddChild(Input);
        Panel.AddChild(column);
        AddChild(Panel);
    }

    private void ConnectInput()
    {
        if (Input is not null)
        {
            Input.TextSubmitted += Submit;
            Input.GuiInput += OnInputGuiInput;
        }
    }

    private void RegisterCommands()
    {
        DebugCommands.Register(this, "help", "List commands, or describe one.", Help);
        DebugCommands.Register(this, "clear", "Clear the console.", Clear);
        DebugCommands.Register(
            this,
            "timescale",
            "Show or set Engine.TimeScale (1 is normal speed).",
            (float? scale = null) =>
            {
                if (scale is { } value)
                {
                    Engine.TimeScale = Math.Max(0, value);
                }

                return $"timescale: {Engine.TimeScale.ToString("0.###", CultureInfo.InvariantCulture)}";
            }
        );
    }

    private string Help(string? command = null)
    {
        var commands = DebugCommands.Commands;
        if (command is not null)
        {
            return
                commands.FirstOrDefault(info =>
                    string.Equals(info.Name, command, StringComparison.OrdinalIgnoreCase)
                )
                    is { } info
                ? $"{info.Usage}\n  {info.Description}"
                : $"Unknown command '{command}'.";
        }

        var width = commands.Select(info => info.Name.Length).DefaultIfEmpty(0).Max();
        return string.Join(
            '\n',
            commands.Select(info => $"{info.Name.PadRight(width)}  {info.Description}")
        );
    }

    private void SetOpen(bool open)
    {
        if (open && !IsEnabled)
        {
            return;
        }

        var changed = IsOpen != open;
        IsOpen = open;
        Panel?.Visible = open;

        if (open)
        {
            _previousFocus = GetViewport()?.GuiGetFocusOwner();
            Input?.CallDeferred(Control.MethodName.GrabFocus);
            if (PauseWhileOpen && IsInsideTree() && !GetTree().Paused)
            {
                GetTree().Paused = true;
                _pausedTree = true;
            }
        }
        else
        {
            if (Input is not null && Input.IsInsideTree())
            {
                Input.ReleaseFocus();
            }
            if (
                _previousFocus is not null
                && IsInstanceValid(_previousFocus)
                && _previousFocus.IsVisibleInTree()
            )
            {
                _previousFocus.GrabFocus();
            }

            _previousFocus = null;
            if (_pausedTree && IsInsideTree())
            {
                GetTree().Paused = false;
            }

            _pausedTree = false;
        }

        if (changed)
        {
            EmitSignal(SignalName.Toggled, open);
        }
    }

    private bool IsToggleEvent(InputEvent inputEvent)
    {
        if (
            inputEvent is InputEventKey { Pressed: true, Echo: false } key
            && (key.PhysicalKeycode == ToggleKey || key.Keycode == ToggleKey)
        )
        {
            return true;
        }

        return !ToggleAction.IsEmpty
            && InputMap.HasAction(ToggleAction)
            && inputEvent.IsActionPressed(ToggleAction);
    }

    private void OnInputGuiInput(InputEvent inputEvent)
    {
        if (inputEvent is not InputEventKey { Pressed: true } key)
        {
            return;
        }

        switch (key.Keycode)
        {
            case Key.Up:
                ShowHistory(previous: true);
                break;
            case Key.Down:
                ShowHistory(previous: false);
                break;
            case Key.Tab:
                AutoComplete();
                break;
            default:
                return;
        }

        Input?.AcceptEvent();
    }

    private void Print(string text, Color? color)
    {
        foreach (var line in text.Split('\n'))
        {
            var escaped = line.Replace("[", "[lb]");
            _lines.Add(line);
            _rendered.Add(
                color is { } c ? $"[color=#{c.ToHtml(false)}]{escaped}[/color]" : escaped
            );
        }

        var excess = _lines.Count - MaxLines;
        if (excess > 0)
        {
            _lines.RemoveRange(0, excess);
            _rendered.RemoveRange(0, excess);
        }

        Output?.Text = string.Join('\n', _rendered);
    }

    private void SetInputText(string text)
    {
        Input?.Text = text;
        Input?.CaretColumn = text.Length;
    }

    private static string CommonPrefix(IReadOnlyList<string> values)
    {
        var prefix = values[0];
        foreach (var value in values.Skip(1))
        {
            var length = 0;
            while (
                length < prefix.Length
                && length < value.Length
                && char.ToLowerInvariant(prefix[length]) == char.ToLowerInvariant(value[length])
            )
            {
                length++;
            }

            prefix = prefix[..length];
        }

        return prefix;
    }
}
