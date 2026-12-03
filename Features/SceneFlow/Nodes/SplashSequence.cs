#nullable enable

using System.Collections.Generic;
using Godot;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// Shows its child controls one after another, each fading in, holding for
/// <c>Duration</c> and fading out, over <c>BackgroundColor</c>. Any key, click or button
/// skips the current splash. When the last one is done it emits <c>Finished</c> and, if
/// <c>NextScene</c> is set, changes to it.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class SplashSequence : Control
{
    /// <summary>Seconds each splash is fully shown.</summary>
    [Export]
    public float Duration { get; private set; } = 2f;

    /// <summary>Seconds each splash takes to fade in, and again to fade out. 0 cuts.</summary>
    [Export]
    public float FadeDuration { get; private set; } = 0.5f;

    /// <summary>A key, mouse button, touch or controller button skips the current splash.</summary>
    [Export]
    public bool SkipOnInput { get; private set; } = true;

    [Export]
    public Color BackgroundColor { get; private set; } = Colors.Black;

    /// <summary>
    /// Where to go when the sequence ends, through the <see cref="SceneManager"/> if there is
    /// one. Leave it empty when something else, such as a <see cref="GameLoop"/>, moves on
    /// after <c>Finished</c>.
    /// </summary>
    [Export(PropertyHint.File, "*.tscn,*.scn")]
    public string NextScene { get; private set; } = "";

    [Signal]
    public delegate void SplashStartedEventHandler(int index);

    [Signal]
    public delegate void FinishedEventHandler();

    private readonly List<Control> _splashes = [];
    private double _time;

    /// <summary>The splash on screen, or -1 before the first and after the last.</summary>
    public int CurrentIndex { get; private set; } = -1;

    public bool IsFinished { get; private set; }

    private float Fade => Mathf.Max(FadeDuration, 0f);

    private double FadeOutStart => Fade + Mathf.Max(Duration, 0f);

    public override void _Ready()
    {
        _splashes.Clear();
        foreach (var child in GetChildren())
        {
            if (child is Control control)
            {
                control.Visible = false;
                _splashes.Add(control);
            }
        }

        QueueRedraw();
    }

    public override void _Process(double delta)
    {
        if (IsFinished)
        {
            return;
        }

        if (CurrentIndex < 0)
        {
            ShowSplash(0);
            return;
        }

        _time += delta;
        if (_time >= FadeOutStart + Fade)
        {
            ShowSplash(CurrentIndex + 1);
            return;
        }

        _splashes[CurrentIndex].Modulate = Colors.White with { A = AlphaAt(_time) };
    }

    public override void _Draw()
    {
        DrawRect(new Rect2(Vector2.Zero, Size), BackgroundColor);
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        if (!SkipOnInput || IsFinished || !IsSkipInput(@event))
        {
            return;
        }

        Skip();
        GetViewport()?.SetInputAsHandled();
    }

    /// <summary>Fades the current splash out now, from wherever its fade is.</summary>
    public void Skip()
    {
        if (CurrentIndex < 0 || IsFinished || _time >= FadeOutStart)
        {
            return;
        }

        _time = FadeOutStart + (1f - AlphaAt(_time)) * Fade;
    }

    /// <summary>Ends the sequence at once.</summary>
    public void SkipAll()
    {
        if (!IsFinished)
        {
            ShowSplash(_splashes.Count);
        }
    }

    private float AlphaAt(double time)
    {
        if (Fade <= 0f)
        {
            return time < FadeOutStart ? 1f : 0f;
        }

        if (time < Fade)
        {
            return (float)(time / Fade);
        }

        return time < FadeOutStart
            ? 1f
            : (float)Mathf.Clamp(1 - (time - FadeOutStart) / Fade, 0, 1);
    }

    private void ShowSplash(int index)
    {
        if (CurrentIndex >= 0 && CurrentIndex < _splashes.Count)
        {
            _splashes[CurrentIndex].Visible = false;
        }

        _time = 0;
        if (index >= _splashes.Count)
        {
            CurrentIndex = -1;
            Finish();
            return;
        }

        CurrentIndex = index;
        var splash = _splashes[index];
        splash.Modulate = Colors.White with { A = AlphaAt(0) };
        splash.Visible = true;
        EmitSignal(SignalName.SplashStarted, index);
    }

    private void Finish()
    {
        IsFinished = true;
        EmitSignal(SignalName.Finished);

        if (string.IsNullOrEmpty(NextScene) || !IsInsideTree())
        {
            return;
        }

        if (SceneManager.Find(GetTree()) is { } manager)
        {
            manager.ChangeScene(NextScene);
        }
        else
        {
            GetTree().ChangeSceneToFile(NextScene);
        }
    }

    private static bool IsSkipInput(InputEvent @event)
    {
        return @event switch
        {
            InputEventKey key => key.Pressed && !key.Echo,
            InputEventMouseButton mouse => mouse.Pressed,
            InputEventJoypadButton button => button.Pressed,
            InputEventScreenTouch touch => touch.Pressed,
            _ => false,
        };
    }
}
