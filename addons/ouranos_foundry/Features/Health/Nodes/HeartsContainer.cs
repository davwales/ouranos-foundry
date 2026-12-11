#nullable enable

using System.Collections.Generic;
using Godot;
using Ouranos.Foundry.Features.Health.Types;
using Ouranos.Foundry.Features.Health.Utils;

namespace Ouranos.Foundry.Features.Health.Nodes;

/// <summary>
/// A row of hearts, each worth <c>HealthPointsPerHeart</c>. Assign the three textures for
/// your own art; without them the hearts are squares in the three colours. Health is
/// rounded up to the next half heart, so anything alive shows at least half a heart.
/// Space the hearts with the container's <c>separation</c> theme constant, and override
/// <see cref="CreateHeart"/> and <see cref="UpdateHeart"/> for anything else (animated
/// hearts, a different look per row).
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class HeartsContainer : HBoxContainer
{
    [Export]
    public HealthComponent? Target { get; private set; }

    [Export]
    public float HealthPointsPerHeart { get; private set; } = 20f;

    [Export]
    public Vector2 HeartSize { get; private set; } = new(24, 24);

    [ExportGroup("Textures")]
    [Export]
    public Texture2D? FullTexture { get; private set; }

    /// <summary>Without one, a half heart shows <c>FullTexture</c>: whole hearts only.</summary>
    [Export]
    public Texture2D? HalfTexture { get; private set; }

    [Export]
    public Texture2D? EmptyTexture { get; private set; }

    /// <summary>The colours of hearts without a texture.</summary>
    [ExportGroup("Colors")]
    [Export]
    public Color FullColor { get; private set; } = new(0.9f, 0.1f, 0.1f);

    [Export]
    public Color HalfColor { get; private set; } = new(0.45f, 0.05f, 0.05f);

    [Export]
    public Color EmptyColor { get; private set; } = new(0.15f, 0.15f, 0.15f);

    private readonly HealthMonitorConnection _connection = new();
    private readonly List<Control> _hearts = [];

    // What a heart without a texture stretches and tints.
    private Texture2D? _blank;

    /// <summary>
    /// The state of heart <paramref name="index"/> (0 is the first) at
    /// <paramref name="health"/>, rounded up to the next half heart.
    /// </summary>
    public static HeartState GetHeartState(float health, float healthPerHeart, int index)
    {
        if (health <= 0f || healthPerHeart <= 0f)
        {
            return HeartState.Empty;
        }

        // The margin keeps 60 / 20 at three hearts when the division lands a hair above.
        var halves = Mathf.CeilToInt(health / healthPerHeart * 2f - 0.0001f) - index * 2;
        return halves >= 2 ? HeartState.Full
            : halves == 1 ? HeartState.Half
            : HeartState.Empty;
    }

    public override void _Ready()
    {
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
    }

    /// <summary>
    /// Builds the control for one heart. The default is a <c>TextureRect</c> of
    /// <c>HeartSize</c>.
    /// </summary>
    protected virtual Control CreateHeart(int index)
    {
        return new TextureRect
        {
            CustomMinimumSize = HeartSize,
            ExpandMode = TextureRect.ExpandModeEnum.IgnoreSize,
            StretchMode = TextureRect.StretchModeEnum.KeepAspectCentered,
            MouseFilter = MouseFilterEnum.Ignore,
        };
    }

    /// <summary>
    /// Shows <paramref name="state"/> on a heart made by <see cref="CreateHeart"/>, whenever
    /// health changes. The default sets the state's texture, or its colour without one.
    /// </summary>
    protected virtual void UpdateHeart(Control heart, int index, HeartState state)
    {
        if (heart is not TextureRect rect)
        {
            return;
        }

        var (texture, color) = state switch
        {
            HeartState.Full => (FullTexture, FullColor),
            HeartState.Half => (HalfTexture ?? FullTexture, HalfColor),
            _ => (EmptyTexture, EmptyColor),
        };

        rect.Texture = texture ?? (_blank ??= CreateBlank());
        rect.SelfModulate = texture is null ? color : Colors.White;
    }

    private void OnHealthChanged(float current, float max)
    {
        var count = HealthPointsPerHeart > 0f ? Mathf.CeilToInt(max / HealthPointsPerHeart) : 0;

        while (_hearts.Count > count)
        {
            var heart = _hearts[^1];
            _hearts.RemoveAt(_hearts.Count - 1);
            RemoveChild(heart);
            heart.Free();
        }

        while (_hearts.Count < count)
        {
            var heart = CreateHeart(_hearts.Count);
            _hearts.Add(heart);
            AddChild(heart);
        }

        for (var i = 0; i < count; i++)
        {
            UpdateHeart(_hearts[i], i, GetHeartState(current, HealthPointsPerHeart, i));
        }
    }

    private static ImageTexture CreateBlank()
    {
        var image = Image.CreateEmpty(1, 1, false, Image.Format.Rgba8);
        image.Fill(Colors.White);
        return ImageTexture.CreateFromImage(image);
    }
}
