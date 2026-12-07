#nullable enable

using System;
using System.Collections.Generic;
using System.Threading.Tasks;
using Godot;
using Ouranos.Foundry.Features.SceneFlow.Utils;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// Changes scenes behind a transition, loading the next scene in the background. Meant as an
/// autoload. A change covers the screen with the transition, loads the scene on a worker
/// thread (showing <c>LoadingScreen</c> when that takes a while), swaps it in and reveals it.
/// It uses a child <see cref="SceneTransition"/>, or creates a <see cref="FadeTransition"/>.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class SceneManager : Node
{
    /// <summary>Every manager in the tree is in this group; see <c>Find</c>.</summary>
    public const string Group = "scene_manager";

    private const int LoadingScreenLayer = 110;

    /// <summary>A scene shown above the transition while a load runs. A
    /// <see cref="Nodes.LoadingScreen"/> root is given the progress.</summary>
    [Export]
    public PackedScene? LoadingScreen { get; private set; }

    /// <summary>Seconds a load must run before the loading screen appears, so quick loads
    /// don't flash it.</summary>
    [Export]
    public float LoadingScreenDelay { get; private set; } = 0.2f;

    /// <summary>Seconds the loading screen stays up once shown, so it doesn't flicker.</summary>
    [Export]
    public float MinimumLoadingScreenTime { get; private set; } = 0.5f;

    /// <summary>
    /// Where scenes go. Unset, a change replaces the tree's current scene. Set, it replaces the
    /// children of this node instead, so the nodes around it (a HUD, a persistent world root)
    /// stay.
    /// </summary>
    [Export]
    public Node? SceneContainer { get; private set; }

    [Signal]
    public delegate void SceneChangeStartedEventHandler(string path);

    /// <summary>Progress of the background load, from 0 to 1.</summary>
    [Signal]
    public delegate void LoadProgressEventHandler(string path, float progress);

    /// <summary>
    /// The new scene is current and ready, and the transition still covers it. The change
    /// itself ends when the reveal does.
    /// </summary>
    [Signal]
    public delegate void SceneChangedEventHandler(string path);

    [Signal]
    public delegate void SceneChangeFailedEventHandler(string path, string error);

    /// <summary>
    /// A change that started is over, whether it succeeded or failed: the screen is revealed
    /// and <c>IsChanging</c> is false, so another change can start.
    /// </summary>
    [Signal]
    public delegate void SceneChangeFinishedEventHandler(string path);

    private readonly HashSet<string> _requested = [];
    private SceneTransition? _transition;
    private CanvasLayer? _loadingLayer;

    // Reveal holds are taken from the moment the new scene enters the tree until the reveal.
    private bool _acceptsHolds;
    private int _revealHolds;

    public SceneManager()
    {
        // Changes run, and transitions animate, while the game is paused.
        ProcessMode = ProcessModeEnum.Always;
    }

    /// <summary>True from a change's start until its reveal ends.</summary>
    public bool IsChanging { get; private set; }

    /// <summary>
    /// The data passed to the change that produced the current scene (which spawn point to
    /// enter at, a seed, …); empty when none was passed. It is set before the scene enters the
    /// tree, so the scene can read it in <c>_Ready</c>.
    /// </summary>
    public Godot.Collections.Dictionary SceneData { get; private set; } = [];

    /// <summary>The transition used when a change doesn't pass its own.</summary>
    public SceneTransition Transition => _transition ??= FindOrCreateTransition();

    /// <summary>The current scene: the tree's, or the last child of <c>SceneContainer</c>.</summary>
    public Node? CurrentScene
    {
        get
        {
            if (SceneContainer is not null)
            {
                var count = SceneContainer.GetChildCount();
                return count > 0 ? SceneContainer.GetChild(count - 1) : null;
            }

            return IsInsideTree() ? GetTree().CurrentScene : null;
        }
    }

    /// <summary>The first manager in the tree, e.g. the autoload, or null.</summary>
    public static SceneManager? Find(SceneTree tree)
    {
        return tree.GetFirstNodeInGroup(Group) as SceneManager;
    }

    public override void _EnterTree()
    {
        AddToGroup(Group);
    }

    /// <summary>
    /// Changes to the scene at <paramref name="path"/> (<c>res://</c> or <c>uid://</c>),
    /// behind <paramref name="transition"/> or <c>Transition</c>. Returns false, changing
    /// nothing, when a change is already running or the path isn't a resource. The new scene
    /// finds <paramref name="data"/> in <c>SceneData</c>.
    /// </summary>
    public bool ChangeScene(
        string path,
        SceneTransition? transition = null,
        Godot.Collections.Dictionary? data = null
    )
    {
        path = ScenePaths.Normalize(path);
        if (!CanStart(path))
        {
            return false;
        }

        if (!ResourceLoader.Exists(path))
        {
            var error = $"No resource at '{path}'.";
            GD.PushError($"SceneManager: {error}");
            EmitSignal(SignalName.SceneChangeFailed, path, error);
            return false;
        }

        Start(path, null, transition, data);
        return true;
    }

    /// <summary>Changes to an already loaded scene, behind a transition.</summary>
    public bool ChangeSceneToPacked(
        PackedScene scene,
        SceneTransition? transition = null,
        Godot.Collections.Dictionary? data = null
    )
    {
        if (!CanStart(scene.ResourcePath))
        {
            return false;
        }

        Start(scene.ResourcePath, scene, transition, data);
        return true;
    }

    /// <summary>
    /// Changes to a fresh copy of the current scene, e.g. to retry a level. It gets the same
    /// <c>SceneData</c>, so a retry starts from the same entrance.
    /// </summary>
    public bool ReloadCurrentScene(SceneTransition? transition = null)
    {
        var path = CurrentScene?.SceneFilePath;
        if (string.IsNullOrEmpty(path))
        {
            GD.PushError("SceneManager: the current scene wasn't loaded from a file.");
            return false;
        }

        return ChangeScene(path, transition, SceneData);
    }

    /// <summary>
    /// Keeps the transition (and the loading screen, if it is showing) over a scene that isn't
    /// ready to be seen when it enters the tree, e.g. one that generates its world on a worker
    /// thread. Call it from the new scene's <c>_Ready</c> or a <c>SceneChanged</c> handler,
    /// and <c>ReleaseReveal</c> once per call when the scene is ready. Outside that window
    /// (a scene run on its own, or already revealed) it does nothing and returns false. The
    /// holds end with the scene: if it is freed or replaced, the change finishes.
    /// </summary>
    public bool HoldReveal()
    {
        if (!_acceptsHolds)
        {
            return false;
        }

        _revealHolds++;
        return true;
    }

    /// <summary>Ends one <c>HoldReveal</c>. The reveal starts when none are left.</summary>
    public void ReleaseReveal()
    {
        if (_revealHolds > 0)
        {
            _revealHolds--;
        }
    }

    /// <summary>
    /// Starts loading a scene in the background, so a later <c>ChangeScene</c> to it is
    /// quick. Returns false when the path isn't a resource.
    /// </summary>
    public bool Preload(string path)
    {
        path = ScenePaths.Normalize(path);
        if (!ResourceLoader.Exists(path))
        {
            GD.PushError($"SceneManager: can't preload '{path}': no resource there.");
            return false;
        }

        return Request(path);
    }

    private bool CanStart(string path)
    {
        if (IsChanging)
        {
            GD.PushWarning($"SceneManager: a scene change is running; ignoring '{path}'.");
            return false;
        }

        if (!IsInsideTree())
        {
            GD.PushError("SceneManager: not in the scene tree.");
            return false;
        }

        return true;
    }

    private async void Start(
        string path,
        PackedScene? scene,
        SceneTransition? transition,
        Godot.Collections.Dictionary? data
    )
    {
        IsChanging = true;
        transition ??= Transition;
        EmitSignal(SignalName.SceneChangeStarted, path);

        string? error = null;
        try
        {
            if (scene is null && !Request(path))
            {
                throw new InvalidOperationException($"Can't load '{path}'.");
            }

            await Play(transition, cover: true);
            scene ??= await Load(path);
            if (!IsInstanceValid(this))
            {
                return;
            }

            await Swap(scene, data ?? []);
            EmitSignal(SignalName.SceneChanged, path);

            // Holds belong to the scene they were taken for, so they can't outlive it.
            var held = CurrentScene;
            while (_revealHolds > 0 && IsInstanceValid(held) && held == CurrentScene)
            {
                await NextFrame();
                if (!IsInstanceValid(this))
                {
                    return;
                }
            }
        }
        catch (Exception e)
        {
            error = e.Message;
            GD.PushError($"SceneManager: changing to '{path}' failed: {e.Message}");
        }

        if (!IsInstanceValid(this))
        {
            return;
        }

        _acceptsHolds = false;
        _revealHolds = 0;
        HideLoadingScreen();

        try
        {
            await Play(transition, cover: false);
        }
        catch (Exception e)
        {
            GD.PushError($"SceneManager: revealing '{path}' failed: {e.Message}");
        }

        if (!IsInstanceValid(this))
        {
            return;
        }

        IsChanging = false;
        if (error is not null)
        {
            EmitSignal(SignalName.SceneChangeFailed, path, error);
        }

        EmitSignal(SignalName.SceneChangeFinished, path);
    }

    /// <summary>
    /// Covers or reveals, without waiting on a transition that can't finish: one outside the
    /// tree (e.g. removed with the outgoing scene) is skipped, and one that leaves it part-way
    /// is abandoned.
    /// </summary>
    private static async Task Play(SceneTransition transition, bool cover)
    {
        if (!IsInstanceValid(transition) || !transition.IsInsideTree())
        {
            return;
        }

        var left = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        void OnTreeExiting()
        {
            left.TrySetResult();
        }

        transition.TreeExiting += OnTreeExiting;
        try
        {
            await await Task.WhenAny(cover ? transition.Cover() : transition.Reveal(), left.Task);
        }
        finally
        {
            if (IsInstanceValid(transition))
            {
                transition.TreeExiting -= OnTreeExiting;
            }
        }
    }

    private bool Request(string path)
    {
        if (_requested.Contains(path))
        {
            return true;
        }

        if (ResourceLoader.LoadThreadedRequest(path) != Error.Ok)
        {
            return false;
        }

        _requested.Add(path);
        return true;
    }

    private async Task<PackedScene> Load(string path)
    {
        var started = Time.GetTicksMsec();
        ulong? shownAt = null;
        var progress = new Godot.Collections.Array();
        try
        {
            while (true)
            {
                var status = ResourceLoader.LoadThreadedGetStatus(path, progress);
                var value =
                    status == ResourceLoader.ThreadLoadStatus.Loaded ? 1f
                    : progress.Count > 0 ? progress[0].AsSingle()
                    : 0f;
                ReportProgress(path, value);

                if (status == ResourceLoader.ThreadLoadStatus.Loaded)
                {
                    break;
                }

                if (status != ResourceLoader.ThreadLoadStatus.InProgress)
                {
                    throw new InvalidOperationException($"Loading '{path}' failed ({status}).");
                }

                if (shownAt is null && Elapsed(started) >= LoadingScreenDelay)
                {
                    shownAt = ShowLoadingScreen() ? Time.GetTicksMsec() : 0;
                }

                await NextFrame();
            }

            // A load that finished between frames still shows a screen it has passed the delay for.
            if (shownAt is null && LoadingScreenDelay <= 0f && ShowLoadingScreen())
            {
                shownAt = Time.GetTicksMsec();
                ReportProgress(path, 1f);
            }

            while (shownAt is > 0 && Elapsed(shownAt.Value) < MinimumLoadingScreenTime)
            {
                await NextFrame();
            }
        }
        finally
        {
            _requested.Remove(path);
        }

        return ResourceLoader.LoadThreadedGet(path) as PackedScene
            ?? throw new InvalidOperationException($"'{path}' is not a scene.");
    }

    private async Task Swap(PackedScene scene, Godot.Collections.Dictionary data)
    {
        if (SceneContainer is not null)
        {
            var instance = scene.Instantiate();
            foreach (var child in SceneContainer.GetChildren())
            {
                SceneContainer.RemoveChild(child);
                child.QueueFree();
            }

            BeginScene(data);
            SceneContainer.AddChild(instance);
            return;
        }

        var tree = GetTree();
        var previous = tree.CurrentScene;
        var error = tree.ChangeSceneToPacked(scene);
        if (error != Error.Ok)
        {
            throw new InvalidOperationException($"SceneTree refused the scene ({error}).");
        }

        BeginScene(data);

        // ChangeSceneToPacked swaps at the end of the frame.
        while (tree.CurrentScene is null || tree.CurrentScene == previous)
        {
            await NextFrame();
        }
    }

    // From here the new scene is entering the tree: it can read its data and hold the reveal.
    private void BeginScene(Godot.Collections.Dictionary data)
    {
        SceneData = data;
        _acceptsHolds = true;
    }

    private void ReportProgress(string path, float progress)
    {
        EmitSignal(SignalName.LoadProgress, path, progress);
        if (_loadingLayer?.GetChildOrNull<LoadingScreen>(0) is { } screen)
        {
            screen.SetProgress(progress);
        }
    }

    private bool ShowLoadingScreen()
    {
        if (LoadingScreen is null)
        {
            return false;
        }

        _loadingLayer = new CanvasLayer { Name = "LoadingScreenLayer", Layer = LoadingScreenLayer };
        _loadingLayer.AddChild(LoadingScreen.Instantiate());
        AddChild(_loadingLayer);
        return true;
    }

    private void HideLoadingScreen()
    {
        if (_loadingLayer is not null && IsInstanceValid(_loadingLayer))
        {
            _loadingLayer.QueueFree();
        }

        _loadingLayer = null;
    }

    private SignalAwaiter NextFrame()
    {
        return ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    private static float Elapsed(ulong sinceMsec)
    {
        return (Time.GetTicksMsec() - sinceMsec) / 1000f;
    }

    private SceneTransition FindOrCreateTransition()
    {
        foreach (var child in GetChildren())
        {
            if (child is SceneTransition transition)
            {
                return transition;
            }
        }

        var fade = new FadeTransition { Name = "Transition" };
        AddChild(fade);
        return fade;
    }
}
