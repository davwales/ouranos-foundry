#nullable enable

using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Features.SceneFlow.Utils;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// The game's top-level flow as a <see cref="StateMachine"/>, meant as an autoload scene:
/// Boot → Splash → MainMenu → Playing ⇄ Paused → GameOver. Without <c>State</c> children
/// it builds those states from its scene exports; add your own <see cref="GameLoopState"/>s
/// (or plain states) instead for another flow. Scenes change through <c>Scenes</c>: a child
/// <see cref="SceneManager"/>, else the one in the tree, else one it creates.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class GameLoop : StateMachine
{
    public const string BootState = "Boot";
    public const string SplashState = "Splash";
    public const string MainMenuState = "MainMenu";
    public const string PlayingState = "Playing";
    public const string PausedState = "Paused";
    public const string GameOverState = "GameOver";

    /// <summary>A scene whose root emits <c>Finished</c>, usually a <see cref="SplashSequence"/>.</summary>
    [Export(PropertyHint.File, "*.tscn,*.scn")]
    public string SplashScene { get; private set; } = "";

    [Export(PropertyHint.File, "*.tscn,*.scn")]
    public string MainMenuScene { get; private set; } = "";

    [Export(PropertyHint.File, "*.tscn,*.scn")]
    public string GameScene { get; private set; } = "";

    [Export(PropertyHint.File, "*.tscn,*.scn")]
    public string GameOverScene { get; private set; } = "";

    /// <summary>Shown over the game while paused.</summary>
    [Export]
    public PackedScene? PauseMenuScene { get; private set; }

    /// <summary>The input action that pauses and resumes. Empty turns that off.</summary>
    [Export]
    public StringName PauseAction { get; private set; } = "ui_cancel";

    /// <summary>
    /// Where <c>Begin</c> goes. Empty means the first <see cref="GameLoopState"/> with a scene,
    /// or Playing: with the default states, Splash, else MainMenu, else Playing.
    /// </summary>
    [Export]
    public StringName StartState { get; private set; } = "";

    private SceneManager? _scenes;
    private SceneManager? _subscribed;

    public GameLoop()
    {
        // Runs while the game is paused, to resume it and to drive the pause menu.
        ProcessMode = ProcessModeEnum.Always;
    }

    public SceneManager Scenes => _scenes ??= FindOrCreateSceneManager();

    public override void _Ready()
    {
        if (!GetChildren().OfType<State>().Any())
        {
            CreateDefaultStates();
        }

        if (GetNodeOrNull<State>(BootState) is null)
        {
            var boot = new State { Name = BootState };
            AddChild(boot);
            MoveChild(boot, 0);
        }

        SubscribeAll();
        base._Ready();

        // Autoloads are ready before the main scene is added, so look at it a moment later.
        Callable.From(Boot).CallDeferred();
    }

    public override void _EnterTree()
    {
        base._EnterTree();
        if (IsNodeReady())
        {
            SubscribeAll();
        }
    }

    public override void _ExitTree()
    {
        UnsubscribeAll();
        base._ExitTree();
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        if (
            !PauseAction.IsEmpty
            && InputMap.HasAction(PauseAction)
            && @event.IsActionPressed(PauseAction)
            && (CanPause() || IsIn(PausedState))
        )
        {
            TogglePause();
            GetViewport()?.SetInputAsHandled();
            return;
        }

        base._UnhandledInput(@event);
    }

    /// <summary>Goes to the start state, as when the game launches from its main scene.</summary>
    public bool Begin()
    {
        return ResolveStartState() is { } start && TransitionTo(start);
    }

    public bool StartGame()
    {
        return TransitionTo(PlayingState);
    }

    /// <summary>Starts the game scene afresh, from Playing, Paused or anywhere else.</summary>
    public bool RestartGame()
    {
        if (!IsIn(PlayingState) && !TransitionTo(PlayingState))
        {
            return false;
        }

        // Entering Playing from another scene already loads a fresh one.
        return Scenes.IsChanging || Scenes.ReloadCurrentScene();
    }

    public bool Pause()
    {
        return CanPause() && TransitionTo(PausedState);
    }

    /// <summary>Leaves Paused for the state it paused.</summary>
    public bool Resume()
    {
        return IsIn(PausedState) && TransitionTo(PreviousState?.Name ?? PlayingState);
    }

    public bool TogglePause()
    {
        return IsIn(PausedState) ? Resume() : Pause();
    }

    public bool EndGame()
    {
        return TransitionTo(GameOverState);
    }

    public bool ReturnToMainMenu()
    {
        return TransitionTo(MainMenuState);
    }

    /// <summary>Whether <c>Pause</c> may pause now. By default, only from Playing.</summary>
    protected virtual bool CanPause()
    {
        return IsIn(PlayingState) && States.ContainsKey(PausedState);
    }

    /// <summary>
    /// The state to enter at launch. The state whose scene is current, so running a level
    /// from the editor starts in it; the start state when the current scene is the project's
    /// main scene (or there is none); otherwise null, staying in Boot, so running an
    /// unrelated scene isn't taken over.
    /// </summary>
    protected virtual StringName? ResolveBootState(Node? currentScene)
    {
        var path = currentScene?.SceneFilePath ?? "";
        foreach (var state in States.Values.OfType<GameLoopState>())
        {
            if (ScenePaths.AreSame(state.Scene, path))
            {
                return state.Name;
            }
        }

        return currentScene is null || ScenePaths.AreSame(path, ScenePaths.MainScene())
            ? ResolveStartState()
            : null;
    }

    private bool IsIn(StringName state)
    {
        return CurrentState?.Name == state;
    }

    private void Boot()
    {
        if (!IsInsideTree() || !IsIn(BootState))
        {
            return;
        }

        if (ResolveBootState(Scenes.CurrentScene) is { } state)
        {
            TransitionTo(state);
        }
    }

    private StringName? ResolveStartState()
    {
        if (!StartState.IsEmpty)
        {
            return StartState;
        }

        var first = GetChildren()
            .OfType<GameLoopState>()
            .FirstOrDefault(state => !string.IsNullOrEmpty(state.Scene));
        if (first is not null)
        {
            return first.Name;
        }

        return States.ContainsKey(PlayingState) ? new StringName(PlayingState) : null;
    }

    private void CreateDefaultStates()
    {
        var afterSplash = string.IsNullOrEmpty(MainMenuScene) ? PlayingState : MainMenuState;
        AddChild(new State { Name = BootState });
        AddState(
            SplashState,
            new GameLoopState().Configure(
                SplashScene,
                advanceSignal: "Finished",
                nextState: afterSplash
            )
        );
        AddState(MainMenuState, new GameLoopState().Configure(MainMenuScene));
        AddState(PlayingState, new GameLoopState().Configure(GameScene));
        AddState(
            PausedState,
            new GameLoopState().Configure(pauseTree: true, overlay: PauseMenuScene)
        );
        AddState(GameOverState, new GameLoopState().Configure(GameOverScene));
    }

    private void AddState(string name, State state)
    {
        state.Name = name;
        AddChild(state);
    }

    private void SubscribeAll()
    {
        foreach (var state in GetChildren().OfType<GameLoopState>())
        {
            state.SceneRequested -= OnSceneRequested;
            state.SceneRequested += OnSceneRequested;
        }

        if (_subscribed != Scenes)
        {
            DisconnectScenes();
            _subscribed = Scenes;
            _subscribed.SceneChanged += OnSceneChanged;
        }
    }

    private void UnsubscribeAll()
    {
        foreach (var state in GetChildren().OfType<GameLoopState>())
        {
            state.SceneRequested -= OnSceneRequested;
        }

        DisconnectScenes();
    }

    private void DisconnectScenes()
    {
        if (_subscribed is not null && IsInstanceValid(_subscribed))
        {
            _subscribed.SceneChanged -= OnSceneChanged;
        }

        _subscribed = null;
    }

    private void OnSceneRequested(string path)
    {
        if (Scenes.CurrentScene is { } current && ScenePaths.AreSame(path, current.SceneFilePath))
        {
            (CurrentState as GameLoopState)?.OnSceneReady(current);
            return;
        }

        Scenes.ChangeScene(path);
    }

    private void OnSceneChanged(string path)
    {
        if (
            CurrentState is GameLoopState state
            && ScenePaths.AreSame(state.Scene, path)
            && Scenes.CurrentScene is { } scene
        )
        {
            state.OnSceneReady(scene);
        }
    }

    private SceneManager FindOrCreateSceneManager()
    {
        if (GetChildren().OfType<SceneManager>().FirstOrDefault() is { } child)
        {
            return child;
        }

        if (IsInsideTree() && SceneManager.Find(GetTree()) is { } existing)
        {
            return existing;
        }

        var created = new SceneManager { Name = "Scenes" };
        AddChild(created);
        return created;
    }
}
