#nullable enable

using Godot;
using Ouranos.Foundry.Features.Health.Utils;
using Range = Godot.Range;

namespace Ouranos.Foundry.Features.Health.Nodes;

/// <summary>
/// A HUD health bar with a lagging layer that shows how much the last hits took.
/// <para>
/// With nothing assigned it builds two flat bars from the colours below. For your own
/// look, add any <c>Range</c> (a themed <c>ProgressBar</c>, a <c>TextureProgressBar</c>)
/// as a child and assign it to <c>Bar</c>, and optionally another, drawn behind it, to
/// <c>LagBar</c>: the monitor then only sets their <c>max_value</c> and <c>value</c>.
/// </para>
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class PlayerHealthBar : Control
{
    [Export]
    public HealthComponent? Target { get; private set; }

    /// <summary>Your own bar. Null: one is built from the colours.</summary>
    [Export]
    public Range? Bar { get; private set; }

    /// <summary>Your own lagging bar, behind <c>Bar</c>. Null with a <c>Bar</c>: no lag layer.</summary>
    [Export]
    public Range? LagBar { get; private set; }

    /// <summary>How long the lagging layer takes to empty a full bar. 0: it doesn't lag.</summary>
    [Export(PropertyHint.Range, "0,5,0.01,or_greater,suffix:s")]
    public float CatchUpDuration { get; private set; } = 0.5f;

    /// <summary>How long the lagging layer waits after a hit before it starts to follow.</summary>
    [Export(PropertyHint.Range, "0,5,0.01,or_greater,suffix:s")]
    public float CatchUpDelay { get; private set; }

    /// <summary>The look of the built-in bars. Unused with a <c>Bar</c> of your own.</summary>
    [ExportGroup("Built-in Bar")]
    [Export]
    public Vector2 BarSize { get; private set; } = new(300, 24);

    [Export]
    public Color FillColor { get; private set; } = Colors.Red;

    [Export]
    public Color LagColor { get; private set; } = new(0.6f, 0.1f, 0.1f);

    [Export]
    public Color BackgroundColor { get; private set; } = new(0.15f, 0.15f, 0.15f);

    private readonly HealthMonitorConnection _connection = new();

    // Kept apart from LagBar.Value, which a bar with a coarse step would round.
    private double _lagValue;
    private double _delayLeft;

    public override void _Ready()
    {
        if (Bar is null)
        {
            LagBar ??= AddBuiltInBar(LagColor, BackgroundColor);
            Bar = AddBuiltInBar(FillColor, Colors.Transparent);
            CustomMinimumSize = CustomMinimumSize.Max(BarSize);
        }

        SetProcess(false);
        MonitorHealthComponent(Target);
    }

    public override void _EnterTree()
    {
        // _Ready runs only once, so reconnect when the monitor is re-added to the tree.
        if (IsNodeReady())
        {
            MonitorHealthComponent(IsInstanceValid(Target) ? Target : null);
        }
    }

    public override void _ExitTree()
    {
        _connection.Disconnect();
    }

    /// <summary>
    /// Shows <paramref name="healthNode"/> from now on (null: nothing). It becomes
    /// <c>Target</c>, so the monitor reconnects to it after leaving and re-entering the tree.
    /// </summary>
    public void MonitorHealthComponent(HealthComponent? healthNode)
    {
        Target = healthNode;
        _connection.Monitor(healthNode, OnHealthChanged);

        // A newly shown component has no last hit to show.
        SetLag(Bar?.Value ?? 0);
    }

    public override void _Process(double delta)
    {
        if (_delayLeft > 0)
        {
            _delayLeft -= delta;
            return;
        }

        var target = Bar?.Value ?? 0;
        var step = (LagBar?.MaxValue ?? 0) * delta / CatchUpDuration;
        SetLag(Mathf.MoveToward(_lagValue, target, step));
    }

    private void OnHealthChanged(float current, float max)
    {
        HealthBars.Show(Bar, current, max);
        if (LagBar is null)
        {
            return;
        }

        LagBar.MaxValue = Bar?.MaxValue ?? 1;
        if (current < _lagValue && CatchUpDuration > 0f)
        {
            // Every hit holds the lagging layer a little longer.
            _delayLeft = CatchUpDelay;
            SetProcess(true);
        }
        else
        {
            SetLag(current);
        }
    }

    private void SetLag(double value)
    {
        _lagValue = value;
        LagBar?.Value = value;

        // Nothing left to catch up with costs nothing per frame.
        SetProcess(LagBar is not null && _lagValue > (Bar?.Value ?? 0));
    }

    private ProgressBar AddBuiltInBar(Color fill, Color background)
    {
        var bar = HealthBars.Create(BarSize, fill, background);
        AddChild(bar);
        bar.SetAnchorsAndOffsetsPreset(LayoutPreset.FullRect);
        return bar;
    }
}
