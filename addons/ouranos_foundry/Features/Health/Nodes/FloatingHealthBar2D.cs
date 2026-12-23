#nullable enable

using Godot;
using Ouranos.Foundry.Features.Health.Utils;
using Range = Godot.Range;

namespace Ouranos.Foundry.Features.Health.Nodes;

/// <summary>
/// An over-head health bar that appears when its target is hurt and fades out again.
/// <para>
/// With nothing assigned it builds a flat bar from the colours below, centred on this
/// node. For your own look, add any <c>Range</c> (a themed <c>ProgressBar</c>, a
/// <c>TextureProgressBar</c>) as a child and assign it to <c>Bar</c>.
/// </para>
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class FloatingHealthBar2D : Node2D
{
    [Export]
    public HealthComponent? Target { get; private set; }

    /// <summary>Your own bar. Null: one is built from the colours.</summary>
    [Export]
    public Range? Bar { get; private set; }

    /// <summary>
    /// How long the bar stays after a hit before it fades. 0: no fading; it shows whenever
    /// health is below the maximum.
    /// </summary>
    [Export(PropertyHint.Range, "0,10,0.01,or_greater,suffix:s")]
    public float DisplayDuration { get; private set; } = 2.0f;

    [Export(PropertyHint.Range, "0,5,0.01,or_greater,suffix:s")]
    public float FadeDuration { get; private set; } = 0.5f;

    /// <summary>The look of the built-in bar. Unused with a <c>Bar</c> of your own.</summary>
    [ExportGroup("Built-in Bar")]
    [Export]
    public Vector2 BarSize { get; private set; } = new(64, 8);

    [Export]
    public Color FillColor { get; private set; } = Colors.Red;

    [Export]
    public Color BackgroundColor { get; private set; } = new(0.2f, 0.2f, 0.2f);

    private readonly HealthMonitorConnection _connection = new();
    private readonly RevealTimer _reveal = new();

    public override void _Ready()
    {
        if (Bar is null)
        {
            Bar = HealthBars.Create(BarSize, FillColor, BackgroundColor);
            Bar.Position = -BarSize / 2f;
            AddChild(Bar);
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
        Reveal(0f);
        _connection.Monitor(healthNode, OnHealthChanged, OnHealthDecreased);
    }

    public override void _Process(double delta)
    {
        Reveal(_reveal.Advance(delta));
    }

    private void OnHealthChanged(float current, float max)
    {
        HealthBars.Show(Bar, current, max);
        if (DisplayDuration <= 0f)
        {
            Reveal(current < max ? 1f : 0f);
        }
    }

    private void OnHealthDecreased(float amount, float current)
    {
        if (DisplayDuration > 0f)
        {
            _reveal.Start(DisplayDuration, FadeDuration);
            Reveal(1f);
        }
    }

    // Shown at this opacity; 0 hides the bar. Processes only while a fade is on its way.
    private void Reveal(float alpha)
    {
        Visible = alpha > 0f;
        Modulate = Modulate with { A = Visible ? alpha : 1f };
        if (!Visible)
        {
            _reveal.Stop();
        }

        SetProcess(_reveal.IsRunning);
    }
}
