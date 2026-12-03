#nullable enable

using Godot;
using Ouranos.Foundry.Core.Nodes;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// A <see cref="GameLoop"/> state that can own a scene, pause the game and show an overlay.
/// Entering it asks the loop for <c>Scene</c> (the loop skips the load when that scene is
/// already current). With <c>AdvanceSignal</c> set, the scene's root emitting that signal
/// moves the loop on to <c>NextState</c>.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class GameLoopState : State
{
    /// <summary>The scene this state plays in. Empty keeps whatever scene is current.</summary>
    [Export(PropertyHint.File, "*.tscn,*.scn")]
    public string Scene { get; private set; } = "";

    /// <summary>Pauses the scene tree while this state is active.</summary>
    [Export]
    public bool PauseTree { get; private set; }

    /// <summary>A scene shown on top while this state is active, e.g. a pause menu.</summary>
    [Export]
    public PackedScene? Overlay { get; private set; }

    [Export]
    public int OverlayLayer { get; private set; } = 50;

    /// <summary>A signal on the scene's root that ends this state, e.g. a splash's
    /// <c>Finished</c>.</summary>
    [Export]
    public StringName AdvanceSignal { get; private set; } = "";

    /// <summary>The state to go to when <c>AdvanceSignal</c> fires.</summary>
    [Export]
    public StringName NextState { get; private set; } = "";

    /// <summary>Asks the loop to change to <c>Scene</c>.</summary>
    [Signal]
    public delegate void SceneRequestedEventHandler(string path);

    private CanvasLayer? _overlay;
    private Node? _advanceSource;
    private Callable? _advanceCallable;

    /// <summary>Configures the state from code, e.g. when building states programmatically.</summary>
    public GameLoopState Configure(
        string scene = "",
        bool pauseTree = false,
        PackedScene? overlay = null,
        StringName? advanceSignal = null,
        StringName? nextState = null
    )
    {
        Scene = scene;
        PauseTree = pauseTree;
        Overlay = overlay;
        AdvanceSignal = advanceSignal ?? "";
        NextState = nextState ?? "";
        return this;
    }

    public override void Enter(StringName previousState)
    {
        if (PauseTree && IsInsideTree())
        {
            GetTree().Paused = true;
        }

        if (Overlay is not null)
        {
            _overlay = new CanvasLayer { Name = "Overlay", Layer = OverlayLayer };
            _overlay.AddChild(Overlay.Instantiate());
            AddChild(_overlay);
        }

        if (!string.IsNullOrEmpty(Scene))
        {
            EmitSignal(SignalName.SceneRequested, Scene);
        }
    }

    public override void Exit(StringName nextState)
    {
        Cleanup();
    }

    public override void _ExitTree()
    {
        // Leaving the tree while active (the loop being freed) must not leave the game paused.
        if (IsActive)
        {
            Cleanup();
        }
    }

    /// <summary>
    /// Called by the loop when this state's scene is current and ready, whether it was just
    /// loaded or already there. Connects <c>AdvanceSignal</c>; override to set up the scene.
    /// </summary>
    public virtual void OnSceneReady(Node scene)
    {
        DisconnectAdvance();
        if (AdvanceSignal.IsEmpty)
        {
            return;
        }

        if (!scene.HasSignal(AdvanceSignal))
        {
            GD.PushWarning(
                $"GameLoopState '{Name}': '{scene.Name}' has no signal '{AdvanceSignal}' to advance on."
            );
            return;
        }

        // The handler has to take as many arguments as the signal has, to ignore them.
        Callable? handler = SignalArgumentCount(scene, AdvanceSignal) switch
        {
            0 => Callable.From(Advance),
            1 => Callable.From((Variant _) => Advance()),
            2 => Callable.From((Variant _, Variant _) => Advance()),
            3 => Callable.From((Variant _, Variant _, Variant _) => Advance()),
            _ => null,
        };
        if (handler is not { } callable)
        {
            GD.PushWarning(
                $"GameLoopState '{Name}': '{AdvanceSignal}' has more than 3 arguments; can't advance on it."
            );
            return;
        }

        scene.Connect(AdvanceSignal, callable);
        _advanceSource = scene;
        _advanceCallable = callable;
    }

    private void Advance()
    {
        if (IsActive && !NextState.IsEmpty)
        {
            RequestTransition(NextState);
        }
    }

    private void Cleanup()
    {
        DisconnectAdvance();

        if (_overlay is not null && IsInstanceValid(_overlay))
        {
            _overlay.QueueFree();
        }

        _overlay = null;

        if (PauseTree && IsInsideTree())
        {
            GetTree().Paused = false;
        }
    }

    private void DisconnectAdvance()
    {
        if (
            _advanceSource is not null
            && _advanceCallable is { } callable
            && IsInstanceValid(_advanceSource)
            && _advanceSource.IsConnected(AdvanceSignal, callable)
        )
        {
            _advanceSource.Disconnect(AdvanceSignal, callable);
        }

        _advanceSource = null;
        _advanceCallable = null;
    }

    private static int SignalArgumentCount(GodotObject source, StringName signal)
    {
        foreach (var info in source.GetSignalList())
        {
            if (info["name"].AsStringName() == signal)
            {
                return info["args"].AsGodotArray().Count;
            }
        }

        return 0;
    }
}
