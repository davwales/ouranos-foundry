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
/// <see cref="DebugOverlay"/> or creates one. While it is open the keyboard is the console's:
/// no key event reaches <c>_UnhandledInput</c>, and code that polls <c>Input</c> can ask
/// <see cref="TextInputFocus.IsTyping"/>. Its text follows the viewport's height, so it fits
/// a low-resolution game. In release builds, unless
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

    /// <summary>
    /// The console's height, as a fraction of the screen. On a small viewport it grows past
    /// this to keep <see cref="MinVisibleLines"/> lines of output in view.
    /// </summary>
    [Export(PropertyHint.Range, "0.1,1,0.05")]
    public float Height { get; private set; } = 0.4f;

    /// <summary>
    /// The text size in pixels. 0 picks one from the viewport's height
    /// (<see cref="DebugFont.AutoSize"/>): 14 at 720p and above, down to 8 for a 320x180
    /// viewport.
    /// </summary>
    [Export(PropertyHint.Range, "0,64,1,or_greater")]
    public int FontSize { get; private set; }

    [Export]
    public int MaxHistory { get; private set; } = 50;

    /// <summary>Older output lines are dropped past this many.</summary>
    [Export]
    public int MaxLines { get; private set; } = 500;

    /// <summary>Emitted when the console opens or closes, e.g. to suspend player input.</summary>
    [Signal]
    public delegate void ToggledEventHandler(bool open);

    /// <summary>The output lines the console keeps in view however small the viewport.</summary>
    public const int MinVisibleLines = 6;

    private static readonly Color ErrorColor = new(1f, 0.45f, 0.4f);
    private static readonly Color EchoColor = new(0.6f, 0.6f, 0.65f);

    private readonly List<string> _lines = [];
    private readonly List<string> _rendered = [];
    private CommandHistory _history = new();
    private IDisposable? _attributed;
    private Control? _previousFocus;
    private bool _pausedTree;
    private StyleBoxFlat? _panelStyle;
    private StyleBoxFlat? _inputStyle;
    private VBoxContainer? _column;
    private Viewport? _viewport;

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
            SetProcessShortcutInput(false);
            return;
        }

        Layer = 128;
        ProcessMode = ProcessModeEnum.Always;
        _history = new CommandHistory(MaxHistory);

        BuildUi();
        MoveChild(Overlay, -1);
        ConnectInput();
        if (FontSize > 0)
        {
            Overlay.SetFontSize(FontSize);
        }

        Relayout();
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

        if (_viewport is not null && IsInstanceValid(_viewport))
        {
            _viewport.SizeChanged -= OnViewportSizeChanged;
        }

        _viewport = null;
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
        else if (IsOpen && inputEvent is InputEventKey { Pressed: true })
        {
            // A click elsewhere can take the input line's focus. Typing takes it back,
            // before the GUI sees this key, so the key isn't lost.
            FocusInput();
        }
    }

    /// <summary>
    /// While the console is open, swallows every key event its input line didn't use (a bare
    /// Shift, a key release, F-keys), so none reaches <c>_UnhandledKeyInput</c> or
    /// <c>_UnhandledInput</c> and fires a gameplay action.
    /// </summary>
    public override void _ShortcutInput(InputEvent inputEvent)
    {
        if (IsOpen && inputEvent is InputEventKey)
        {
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
    /// Sets the text size in pixels, for the console and its overlay. 0 picks one from the
    /// viewport's height.
    /// </summary>
    public void SetFontSize(int size)
    {
        FontSize = size;
        Overlay?.SetFontSize(size);
        if (IsEnabled && IsInsideTree())
        {
            Relayout();
        }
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

    /// <summary>
    /// Creates <c>Panel</c>, <c>Output</c> and <c>Input</c>. Override to build another
    /// layout; keep the three properties set. Sizes are set by <see cref="ApplyLayout"/>.
    /// </summary>
    protected virtual void BuildUi()
    {
        Panel = new PanelContainer { Name = "Panel" };
        Panel.SetAnchorsPreset(Control.LayoutPreset.TopWide);
        _panelStyle = new StyleBoxFlat { BgColor = new Color(0.04f, 0.04f, 0.06f, 0.92f) };
        Panel.AddThemeStyleboxOverride("panel", _panelStyle);

        var font = DebugFont.Create();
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

        Input = new LineEdit
        {
            Name = "Input",
            PlaceholderText = "Type 'help' for commands",
            KeepEditingOnTextSubmit = true,
            CaretBlink = true,
        };
        Input.AddThemeFontOverride("font", font);

        // The default theme's line edit is padded for a desktop UI: too tall at 180p.
        _inputStyle = new StyleBoxFlat { BgColor = new Color(1f, 1f, 1f, 0.07f) };
        Input.AddThemeStyleboxOverride("normal", _inputStyle);
        Input.AddThemeStyleboxOverride("read_only", _inputStyle);
        Input.AddThemeStyleboxOverride("focus", new StyleBoxEmpty());

        _column = new VBoxContainer();
        _column.AddChild(Output);
        _column.AddChild(Input);
        Panel.AddChild(_column);
        AddChild(Panel);
    }

    /// <summary>
    /// Sizes the UI for <paramref name="fontSize"/>: the text, the padding, and the panel's
    /// height (<c>Height</c> of the viewport, or more to fit <see cref="MinVisibleLines"/>).
    /// Runs after <see cref="BuildUi"/> and whenever the viewport is resized or the font size
    /// is set. Override it to size a layout of your own.
    /// </summary>
    protected virtual void ApplyLayout(int fontSize)
    {
        if (Panel is null || Output is null || Input is null)
        {
            return;
        }

        var margin = Mathf.Max(2, Mathf.RoundToInt(fontSize * 0.5f));
        var gap = Mathf.Max(1, margin / 2);
        var inputPadding = Mathf.Max(1, fontSize / 4);

        Output.AddThemeFontSizeOverride("normal_font_size", fontSize);
        Input.AddThemeFontSizeOverride("font_size", fontSize);
        _column?.AddThemeConstantOverride("separation", gap);
        if (_panelStyle is not null)
        {
            _panelStyle.ContentMarginLeft = _panelStyle.ContentMarginRight = margin;
            _panelStyle.ContentMarginTop = _panelStyle.ContentMarginBottom = gap + 1;
        }

        if (_inputStyle is not null)
        {
            _inputStyle.ContentMarginLeft = _inputStyle.ContentMarginRight = inputPadding * 2;
            _inputStyle.ContentMarginTop = _inputStyle.ContentMarginBottom = inputPadding;
        }

        // Height is a share of the screen, but 40% of 180 px is three lines.
        var viewportHeight = GetViewport()?.GetVisibleRect().Size.Y ?? 0f;
        var lineHeight = Output.GetThemeFont("normal_font").GetHeight(fontSize);
        var needed =
            (MinVisibleLines * lineHeight)
            + Input.GetThemeFont("font").GetHeight(fontSize)
            + (2 * inputPadding)
            + gap
            + (2 * (gap + 1));
        var share = viewportHeight > 0 ? Mathf.Max(Height, needed / viewportHeight) : Height;
        Panel.AnchorBottom = Mathf.Clamp(share, 0f, 1f);
        Panel.OffsetBottom = 0;
    }

    private void ConnectInput()
    {
        if (Input is not null)
        {
            Input.TextSubmitted += Submit;
            Input.GuiInput += OnInputGuiInput;
        }

        _viewport = GetViewport();
        _viewport?.SizeChanged += OnViewportSizeChanged;
    }

    private void OnViewportSizeChanged()
    {
        Relayout();
    }

    private void Relayout()
    {
        ApplyLayout(DebugFont.Resolve(FontSize, GetViewport()));
        PlaceOverlay();
    }

    // Below the open console, so the overlay never covers the output.
    private void PlaceOverlay()
    {
        Overlay?.SetTopEdge(IsOpen && Panel is not null ? Panel.AnchorBottom : 0f);
    }

    private void FocusInput()
    {
        if (Input is null || !Input.IsInsideTree() || !Input.IsVisibleInTree())
        {
            return;
        }

        if (!Input.HasFocus())
        {
            Input.GrabFocus();
        }

        if (!Input.IsEditing())
        {
            Input.Edit();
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
        PlaceOverlay();

        if (open)
        {
            _previousFocus = GetViewport()?.GuiGetFocusOwner();
            Callable.From(FocusInput).CallDeferred();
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
