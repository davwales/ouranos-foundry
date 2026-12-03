#nullable enable

using System.Threading.Tasks;
using Godot;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// Fades the screen to <c>Color</c> and back. It draws on its own <c>CanvasLayer</c>, above
/// the game's UI, and blocks mouse input while it covers the screen.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class FadeTransition : SceneTransition
{
    [Export]
    public Color Color { get; private set; } = Colors.Black;

    /// <summary>Seconds for each of the fade out and the fade in. 0 cuts.</summary>
    [Export]
    public float Duration { get; private set; } = 0.3f;

    /// <summary>The <c>CanvasLayer</c> layer it draws on.</summary>
    [Export]
    public int Layer { get; private set; } = 100;

    private ColorRect? _rect;
    private Tween? _tween;

    /// <summary>True while any part of the fade is on screen.</summary>
    public bool IsCovering => _rect is { Visible: true };

    public override Task Cover()
    {
        return FadeTo(1f);
    }

    public override async Task Reveal()
    {
        await FadeTo(0f);
        _rect?.Visible = false;
    }

    private async Task FadeTo(float alpha)
    {
        var rect = EnsureRect();
        rect.Visible = true;
        _tween?.Kill();

        if (Duration <= 0f || !IsInsideTree())
        {
            rect.Modulate = rect.Modulate with { A = alpha };
            return;
        }

        _tween = CreateTween();
        _tween.TweenProperty(rect, "modulate:a", alpha, Duration);
        await ToSignal(_tween, Tween.SignalName.Finished);
    }

    private ColorRect EnsureRect()
    {
        if (_rect is not null)
        {
            return _rect;
        }

        var layer = new CanvasLayer { Name = "FadeLayer", Layer = Layer };
        _rect = new ColorRect
        {
            Color = Color,
            Modulate = Colors.Transparent,
            MouseFilter = Control.MouseFilterEnum.Stop,
            Visible = false,
        };
        _rect.SetAnchorsPreset(Control.LayoutPreset.FullRect);
        layer.AddChild(_rect);
        AddChild(layer);
        return _rect;
    }
}
