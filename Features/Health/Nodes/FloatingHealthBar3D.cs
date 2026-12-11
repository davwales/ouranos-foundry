#nullable enable

using Godot;
using Ouranos.Foundry.Features.Health.Utils;

namespace Ouranos.Foundry.Features.Health.Nodes;

/// <summary>
/// An over-head health bar that appears when its target is hurt and fades out again. It
/// is two unshaded quads centred on this node, so a crowd of them costs no viewports.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class FloatingHealthBar3D : Node3D
{
    [Export]
    public HealthComponent? Target { get; private set; }

    /// <summary>
    /// How long the bar stays after a hit before it fades. 0: no fading; it shows whenever
    /// health is below the maximum.
    /// </summary>
    [Export(PropertyHint.Range, "0,10,0.01,or_greater,suffix:s")]
    public float DisplayDuration { get; private set; } = 2.0f;

    [Export(PropertyHint.Range, "0,5,0.01,or_greater,suffix:s")]
    public float FadeDuration { get; private set; } = 0.5f;

    /// <summary>In pixels, like a <c>Sprite3D</c>: multiplied by <c>PixelSize</c> for metres.</summary>
    [Export]
    public Vector2 BarSize { get; private set; } = new(64, 8);

    [Export(PropertyHint.Range, "0.0001,1,0.0001,or_greater,suffix:m")]
    public float PixelSize { get; private set; } = 0.01f;

    [Export]
    public Color FillColor { get; private set; } = Colors.Red;

    [Export]
    public Color BackgroundColor { get; private set; } = new(0.2f, 0.2f, 0.2f);

    /// <summary>Turns the bar to face the camera.</summary>
    [Export]
    public bool Billboard { get; private set; } = true;

    /// <summary>Draws the bar over everything, so walls and the target itself never hide it.</summary>
    [Export]
    public bool NoDepthTest { get; private set; }

    private readonly HealthMonitorConnection _connection = new();
    private readonly RevealTimer _reveal = new();
    private readonly QuadMesh _fillMesh = new();
    private StandardMaterial3D? _fillMaterial;
    private StandardMaterial3D? _backgroundMaterial;
    private MeshInstance3D? _fill;

    /// <summary>The filled part of the bar, 0 to 1.</summary>
    public float Fill { get; private set; }

    public override void _Ready()
    {
        _backgroundMaterial = CreateMaterial(BackgroundColor, 0);
        _fillMaterial = CreateMaterial(FillColor, 1);
        AddQuad(new QuadMesh { Size = BarSize * PixelSize }, _backgroundMaterial);
        _fill = AddQuad(_fillMesh, _fillMaterial);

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
        Fill = max > 0f ? Mathf.Clamp(current / max, 0f, 1f) : 0f;

        // The fill quad shrinks towards the bar's left edge, a hair in front of the background.
        var size = BarSize * PixelSize;
        _fillMesh.Size = new Vector2(size.X * Fill, size.Y);
        _fillMesh.CenterOffset = new Vector3(size.X * (Fill - 1f) / 2f, 0f, 0.001f);
        _fill?.Visible = Fill > 0f;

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
        _fillMaterial?.AlbedoColor = FillColor with { A = FillColor.A * alpha };
        _backgroundMaterial?.AlbedoColor = BackgroundColor with { A = BackgroundColor.A * alpha };
        if (!Visible)
        {
            _reveal.Stop();
        }

        SetProcess(_reveal.IsRunning);
    }

    private StandardMaterial3D CreateMaterial(Color color, int renderPriority)
    {
        return new StandardMaterial3D
        {
            AlbedoColor = color,
            ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded,
            Transparency = BaseMaterial3D.TransparencyEnum.Alpha,
            BillboardMode = Billboard
                ? BaseMaterial3D.BillboardModeEnum.Enabled
                : BaseMaterial3D.BillboardModeEnum.Disabled,
            BillboardKeepScale = true,
            CullMode = BaseMaterial3D.CullModeEnum.Disabled,
            NoDepthTest = NoDepthTest,
            RenderPriority = renderPriority,
        };
    }

    private MeshInstance3D AddQuad(QuadMesh mesh, Material material)
    {
        var quad = new MeshInstance3D
        {
            Mesh = mesh,
            MaterialOverride = material,
            CastShadow = GeometryInstance3D.ShadowCastingSetting.Off,

            // A billboard turns away from the flat bounds it is culled by.
            ExtraCullMargin = Billboard ? BarSize.X * PixelSize : 0f,
        };
        AddChild(quad);
        return quad;
    }
}
