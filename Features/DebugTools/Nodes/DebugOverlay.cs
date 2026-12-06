#nullable enable

using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;

namespace Ouranos.Foundry.Features.DebugTools.Nodes;

/// <summary>
/// A corner panel showing every <see cref="DebugWatches"/> value and, when the <c>fps</c>
/// toggle is on, FPS, frame time, draw calls, memory and node count. A <c>DebugConsole</c>
/// creates one; add your own to use it without the console. Hidden while it has nothing to
/// show. In release builds it stays hidden and reads nothing, unless <c>EnabledInRelease</c>
/// is set or it belongs to a console that is enabled.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class DebugOverlay : PanelContainer
{
    public const string PerformanceToggle = "fps";
    public const string WatchesToggle = "watches";

    /// <summary>Seconds between refreshes. 0 refreshes every frame.</summary>
    [Export(PropertyHint.Range, "0,2,0.05,or_greater")]
    public float UpdateInterval { get; private set; } = 0.25f;

    /// <summary>The initial state of the <c>fps</c> toggle.</summary>
    [Export]
    public bool ShowPerformance { get; private set; }

    /// <summary>The initial state of the <c>watches</c> toggle.</summary>
    [Export]
    public bool ShowWatches { get; private set; } = true;

    [Export]
    public bool EnabledInRelease { get; private set; }

    private Label? _label;
    private double _sinceRefresh;

    /// <summary>False in a release build, unless <c>EnabledInRelease</c> is set here or on
    /// the parent console.</summary>
    public bool IsEnabled =>
        DebugBuild.IsDebug || EnabledInRelease || GetParent() is DebugConsole { IsEnabled: true };

    /// <summary>The text currently shown.</summary>
    public string Text => _label?.Text ?? "";

    public override void _Ready()
    {
        if (!IsEnabled)
        {
            Visible = false;
            SetProcess(false);
            return;
        }

        ProcessMode = ProcessModeEnum.Always;
        MouseFilter = MouseFilterEnum.Ignore;
        if (GetParent() is CanvasLayer or Viewport or null)
        {
            SetAnchorsPreset(LayoutPreset.TopRight);
            GrowHorizontal = GrowDirection.Begin;
            OffsetLeft = OffsetRight = -8;
            OffsetTop = OffsetBottom = 8;
        }

        AddThemeStyleboxOverride(
            "panel",
            new StyleBoxFlat
            {
                BgColor = new Color(0, 0, 0, 0.6f),
                ContentMarginLeft = 8,
                ContentMarginRight = 8,
                ContentMarginTop = 4,
                ContentMarginBottom = 4,
            }
        );
        _label = new Label { MouseFilter = MouseFilterEnum.Ignore };
        _label.AddThemeFontOverride("font", DebugConsole.CreateMonospaceFont());
        _label.AddThemeFontSizeOverride("font_size", 13);
        AddChild(_label);

        RegisterToggles();
        Refresh();
    }

    public override void _EnterTree()
    {
        if (IsNodeReady() && IsEnabled)
        {
            RegisterToggles();
        }
    }

    public override void _Process(double delta)
    {
        _sinceRefresh += delta;
        if (_sinceRefresh >= UpdateInterval)
        {
            Refresh();
        }
    }

    /// <summary>
    /// Watches the value <paramref name="getter"/> returns, for GDScript:
    /// <c>overlay.Watch("Gold", func(): return gold)</c>. C# calls
    /// <c>DebugWatches.Watch</c> directly.
    /// </summary>
    public void Watch(string label, Callable getter)
    {
        DebugWatches.Watch(label, getter);
    }

    public void Unwatch(string label)
    {
        DebugWatches.Unwatch(label);
    }

    /// <summary>Re-reads every value now.</summary>
    public void Refresh()
    {
        _sinceRefresh = 0;
        if (_label is null)
        {
            return;
        }

        var lines = new List<string>();
        if (ShowPerformance)
        {
            lines.AddRange(FormatPerformance());
        }

        if (ShowWatches)
        {
            var watches = DebugWatches.Read();
            var width = watches.Select(watch => watch.Label.Length).DefaultIfEmpty(0).Max();
            lines.AddRange(
                watches.Select(watch => $"{watch.Label.PadRight(width)}  {watch.Value}")
            );
        }

        _label.Text = string.Join('\n', lines);
        Visible = lines.Count > 0;
    }

    /// <summary>The performance lines. Override to show other <c>Performance</c> monitors.</summary>
    protected virtual IEnumerable<string> FormatPerformance()
    {
        var culture = CultureInfo.InvariantCulture;
        var fps = Performance.GetMonitor(Performance.Monitor.TimeFps);
        var frameMs = Performance.GetMonitor(Performance.Monitor.TimeProcess) * 1000;
        var drawCalls = Performance.GetMonitor(Performance.Monitor.RenderTotalDrawCallsInFrame);
        var memoryMb = Performance.GetMonitor(Performance.Monitor.MemoryStatic) / (1024 * 1024);
        var nodes = Performance.GetMonitor(Performance.Monitor.ObjectNodeCount);
        return
        [
            string.Create(culture, $"FPS {fps:0} ({frameMs:0.0} ms)"),
            string.Create(culture, $"Draw calls {drawCalls:0}"),
            string.Create(culture, $"Memory {memoryMb:0.0} MB"),
            string.Create(culture, $"Nodes {nodes:0}"),
        ];
    }

    // Owned by this node, so they end when it exits the tree.
    private void RegisterToggles()
    {
        DebugCommands.RegisterToggle(
            this,
            PerformanceToggle,
            "Show FPS, frame time, draw calls and memory.",
            SetShowPerformance,
            ShowPerformance
        );
        DebugCommands.RegisterToggle(
            this,
            WatchesToggle,
            "Show watched values.",
            SetShowWatches,
            ShowWatches
        );
    }

    private void SetShowPerformance(bool show)
    {
        ShowPerformance = show;
        Refresh();
    }

    private void SetShowWatches(bool show)
    {
        ShowWatches = show;
        Refresh();
    }
}
