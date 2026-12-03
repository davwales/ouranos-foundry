#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// Optional root for a <see cref="SceneManager"/> loading screen. The manager calls
/// <c>SetProgress</c> while a scene loads, and this fills <c>ProgressBar</c>, easing toward
/// the reported value so a fast load still reads as progress. Any scene works as a loading
/// screen; only a <c>LoadingScreen</c> root receives progress.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class LoadingScreen : Control
{
    [Export]
    public ProgressBar? ProgressBar { get; private set; }

    /// <summary>How fast the bar catches up, in full bars per second. 0 jumps.</summary>
    [Export]
    public float FillSpeed { get; private set; } = 2f;

    /// <summary>The last reported progress, from 0 to 1.</summary>
    public float Progress { get; private set; }

    /// <summary>What the bar shows, easing toward <c>Progress</c>.</summary>
    public float DisplayedProgress { get; private set; }

    /// <summary>Called by the manager with the load's progress, from 0 to 1.</summary>
    public virtual void SetProgress(float progress)
    {
        Progress = Mathf.Clamp(progress, 0f, 1f);
        if (FillSpeed <= 0f)
        {
            Display(Progress);
        }
    }

    public override void _Process(double delta)
    {
        if (FillSpeed > 0f && DisplayedProgress < Progress)
        {
            Display(Mathf.MoveToward(DisplayedProgress, Progress, FillSpeed * (float)delta));
        }
    }

    // Kept apart from the bar, whose step would round away small per-frame increments.
    private void Display(float progress)
    {
        DisplayedProgress = progress;
        ProgressBar?.Ratio = progress;
    }
}
