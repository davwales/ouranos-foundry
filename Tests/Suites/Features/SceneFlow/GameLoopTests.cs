using System.Linq;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.SceneFlow.Nodes;
using Shouldly;
using static Ouranos.Foundry.Tests.Features.SceneFlow.SceneFlowTestScenes;

namespace Ouranos.Foundry.Tests.Features.SceneFlow;

[TestSuite]
[RequireGodotRuntime]
public class GameLoopTests
{
    private static string? _splash;
    private static string? _menu;
    private static string? _game;
    private static string? _gameOver;
    private static string? _unrelated;
    private static string? _nextLevel;
    private static PackedScene? _pauseMenu;

    // A splash without children finishes on its first frame.
    private static string SplashPath =>
        _splash ??= Save("LoopSplash", new SplashSequence { Name = "LoopSplash" });
    private static string MenuPath => _menu ??= SaveNode("LoopMenu");
    private static string GamePath => _game ??= SaveNode("LoopGame");
    private static string GameOverPath => _gameOver ??= SaveNode("LoopGameOver");
    private static string UnrelatedPath => _unrelated ??= SaveNode("LoopUnrelated");
    private static string NextLevelPath => _nextLevel ??= SaveNode("LoopNextLevel");

    private static PackedScene PauseMenu
    {
        get
        {
            if (_pauseMenu is null)
            {
                _pauseMenu = new PackedScene();
                var root = new Control { Name = "PauseMenu" };
                _pauseMenu.Pack(root);
                root.Free();
            }

            return _pauseMenu;
        }
    }

    private sealed class Fixture(GameLoop loop, Node container)
    {
        public GameLoop Loop { get; } = loop;
        public Node Container { get; } = container;

        public void Free()
        {
            Loop.Free();
            Container.Free();
            MainTree.Paused = false;
        }
    }

    /// <summary>A loop with every default scene, swapping scenes inside a container.</summary>
    private static Fixture CreateLoop(
        string? currentScene = null,
        bool withSplash = true,
        string? gameScene = null
    )
    {
        var container = new Node { Name = "Container" };
        if (currentScene is not null)
        {
            container.AddChild(ResourceLoader.Load<PackedScene>(currentScene).Instantiate());
        }

        var loop = new GameLoop()
            .With(GameLoop.PropertyName.SplashScene, withSplash ? SplashPath : "")
            .With(GameLoop.PropertyName.MainMenuScene, MenuPath)
            .With(GameLoop.PropertyName.GameScene, gameScene ?? GamePath)
            .With(GameLoop.PropertyName.GameOverScene, GameOverPath)
            .With(GameLoop.PropertyName.PauseMenuScene, PauseMenu);
        loop.AddChild(CreateManager(container));
        MainTree.Root.AddChild(container);
        MainTree.Root.AddChild(loop);
        return new Fixture(loop, container);
    }

    // Waits out the loop's deferred boot (two frames covers it) and any scene change.
    private static async Task Settle(GameLoop loop)
    {
        await MainTree.ToSignal(MainTree, SceneTree.SignalName.ProcessFrame);
        await MainTree.ToSignal(MainTree, SceneTree.SignalName.ProcessFrame);
        await TestWait.Until(() => !loop.Scenes.IsChanging);
    }

    private static string StateOf(GameLoop loop)
    {
        return loop.CurrentState?.Name.ToString() ?? "";
    }

    [TestCase]
    public void Ready_WithoutStateChildren_CreatesTheDefaultStates()
    {
        // Arrange & Act
        var fixture = CreateLoop();

        // Assert
        fixture
            .Loop.States.Keys.Select(key => key.ToString())
            .ShouldBe(
                ["Boot", "Splash", "MainMenu", "Playing", "Paused", "GameOver"],
                ignoreOrder: true
            );
        StateOf(fixture.Loop).ShouldBe(GameLoop.BootState);

        fixture.Free();
    }

    [TestCase]
    public void Ready_WithCustomStates_KeepsThemAndAddsBoot()
    {
        // Arrange
        var loop = new GameLoop();
        loop.AddChild(new GameLoopState { Name = "Title" });

        // Act
        MainTree.Root.AddChild(loop);

        // Assert
        loop.States.Keys.Select(key => key.ToString())
            .ShouldBe(["Boot", "Title"], ignoreOrder: true);

        loop.Free();
    }

    [TestCase]
    public async Task Boot_WithNoCurrentScene_RunsTheSplashThenTheMainMenu()
    {
        // Arrange
        var fixture = CreateLoop();

        // Act
        await TestWait.Until(() => StateOf(fixture.Loop) == GameLoop.MainMenuState);
        await Settle(fixture.Loop);

        // Assert
        fixture.Loop.Scenes.CurrentScene!.SceneFilePath.ShouldBe(MenuPath);

        fixture.Free();
    }

    [TestCase]
    public async Task Boot_WithoutASplashScene_GoesToTheMainMenu()
    {
        // Arrange
        var fixture = CreateLoop(withSplash: false);

        // Act
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.MainMenuState);

        fixture.Free();
    }

    [TestCase]
    public async Task Boot_WhenTheCurrentSceneBelongsToAState_EntersItWithoutReloading()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        var scene = fixture.Container.GetChild(0);

        // Act
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        fixture.Loop.Scenes.CurrentScene.ShouldBe(scene);

        fixture.Free();
    }

    [TestCase]
    public async Task Boot_WhenTheCurrentSceneIsUnrelated_StaysInBoot()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: UnrelatedPath);

        // Act
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.BootState);
        fixture.Loop.Scenes.CurrentScene!.SceneFilePath.ShouldBe(UnrelatedPath);

        fixture.Free();
    }

    [TestCase]
    public async Task Begin_FromBoot_GoesToTheStartState()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: UnrelatedPath, withSplash: false);
        await Settle(fixture.Loop);

        // Act
        var began = fixture.Loop.Begin();
        await Settle(fixture.Loop);

        // Assert
        began.ShouldBeTrue();
        StateOf(fixture.Loop).ShouldBe(GameLoop.MainMenuState);
        fixture.Loop.Scenes.CurrentScene!.SceneFilePath.ShouldBe(MenuPath);

        fixture.Free();
    }

    [TestCase]
    public async Task StartGame_FromTheMainMenu_LoadsTheGameScene()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: MenuPath);
        await Settle(fixture.Loop);

        // Act
        fixture.Loop.StartGame().ShouldBeTrue();
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        fixture.Loop.Scenes.CurrentScene!.SceneFilePath.ShouldBe(GamePath);

        fixture.Free();
    }

    [TestCase]
    public async Task StartGame_WhileTheMainMenuIsStillFadingIn_LoadsTheGameSceneAfterIt()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: UnrelatedPath, withSplash: false);
        fixture.Loop.Scenes.Transition.With(FadeTransition.PropertyName.Duration, 0.05f);
        await Settle(fixture.Loop);
        fixture.Loop.Begin();
        fixture.Loop.Scenes.IsChanging.ShouldBeTrue();

        // Act
        fixture.Loop.StartGame().ShouldBeTrue();
        await TestWait.Until(() =>
            fixture.Loop.Scenes.CurrentScene?.SceneFilePath == GamePath
            && !fixture.Loop.Scenes.IsChanging
        );

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);

        fixture.Free();
    }

    [TestCase]
    public async Task StartGame_WhenTheGameSceneDoesNotExist_ReturnsToTheMainMenu()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: MenuPath, gameScene: "res://does/not/exist.tscn");
        await Settle(fixture.Loop);
        var menu = fixture.Loop.Scenes.CurrentScene;

        // Act
        fixture.Loop.StartGame();
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.MainMenuState);
        fixture.Loop.Scenes.CurrentScene.ShouldBe(menu);

        fixture.Free();
    }

    [TestCase]
    public async Task StartGame_WhenTheGameSceneFailsToLoad_ReturnsToTheMainMenu()
    {
        // Arrange
        const string notAScene = "user://scene_flow_tests/loop_not_a_scene.tres";
        DirAccess.MakeDirRecursiveAbsolute("user://scene_flow_tests");
        ResourceSaver.Save(new Gradient(), notAScene).ShouldBe(Error.Ok);
        var fixture = CreateLoop(currentScene: MenuPath, gameScene: notAScene);
        await Settle(fixture.Loop);

        // Act
        fixture.Loop.StartGame();
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.MainMenuState);
        fixture.Loop.Scenes.CurrentScene!.SceneFilePath.ShouldBe(MenuPath);

        fixture.Free();
    }

    [TestCase]
    public async Task Pause_FromPlaying_PausesTheTreeAndShowsTheOverlay()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);
        var game = fixture.Loop.Scenes.CurrentScene;

        // Act
        var paused = fixture.Loop.Pause();

        // Assert
        paused.ShouldBeTrue();
        MainTree.Paused.ShouldBeTrue();
        fixture.Loop.GetNodeOrNull("Paused/Overlay/PauseMenu").ShouldNotBeNull();
        fixture.Loop.Scenes.CurrentScene.ShouldBe(game);

        fixture.Free();
    }

    [TestCase]
    public async Task Resume_WhenPaused_UnpausesAndFreesTheOverlayWithoutReloading()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);
        var game = fixture.Loop.Scenes.CurrentScene;
        fixture.Loop.Pause();

        // Act
        var resumed = fixture.Loop.Resume();
        await MainTree.ToSignal(MainTree, SceneTree.SignalName.ProcessFrame);

        // Assert
        resumed.ShouldBeTrue();
        MainTree.Paused.ShouldBeFalse();
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        fixture.Loop.GetNodeOrNull("Paused/Overlay").ShouldBeNull();
        fixture.Loop.Scenes.CurrentScene.ShouldBe(game);
        fixture.Loop.Scenes.IsChanging.ShouldBeFalse();

        fixture.Free();
    }

    [TestCase]
    public async Task Pause_FromTheMainMenu_ReturnsFalse()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: MenuPath);
        await Settle(fixture.Loop);

        // Act
        var paused = fixture.Loop.Pause();

        // Assert
        paused.ShouldBeFalse();
        MainTree.Paused.ShouldBeFalse();

        fixture.Free();
    }

    [TestCase]
    public async Task UnhandledInput_PauseAction_TogglesPause()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);
        using var press = new InputEventAction { Action = "ui_cancel", Pressed = true };

        // Act & Assert
        fixture.Loop._UnhandledInput(press);
        StateOf(fixture.Loop).ShouldBe(GameLoop.PausedState);
        fixture.Loop._UnhandledInput(press);
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        MainTree.Paused.ShouldBeFalse();

        fixture.Free();
    }

    [TestCase]
    public async Task RestartGame_WhenPaused_UnpausesAndReloadsTheGameScene()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);
        var before = fixture.Loop.Scenes.CurrentScene;
        fixture.Loop.Pause();

        // Act
        var restarted = fixture.Loop.RestartGame();
        await Settle(fixture.Loop);

        // Assert
        restarted.ShouldBeTrue();
        MainTree.Paused.ShouldBeFalse();
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        fixture.Loop.Scenes.CurrentScene.ShouldNotBe(before);
        fixture.Loop.Scenes.CurrentScene!.SceneFilePath.ShouldBe(GamePath);

        fixture.Free();
    }

    [TestCase]
    public async Task EndGame_FromPlaying_LoadsTheGameOverScene()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);

        // Act
        fixture.Loop.EndGame().ShouldBeTrue();
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.GameOverState);
        fixture.Loop.Scenes.CurrentScene!.SceneFilePath.ShouldBe(GameOverPath);

        fixture.Free();
    }

    [TestCase]
    public async Task Free_WhilePaused_UnpausesTheTree()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);
        fixture.Loop.Pause();

        // Act
        fixture.Loop.Free();

        // Assert
        MainTree.Paused.ShouldBeFalse();

        fixture.Container.Free();
    }

    // ---- Levels the game opened itself ----

    /// <summary>A loop that is Playing, in a level no state names.</summary>
    private static async Task<Fixture> CreateLoopInTheNextLevel()
    {
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);
        fixture.Loop.Scenes.ChangeScene(NextLevelPath).ShouldBeTrue();
        await Settle(fixture.Loop);
        return fixture;
    }

    [TestCase]
    public async Task Resume_InALevelTheGameChangedTo_StaysInIt()
    {
        // Arrange
        var fixture = await CreateLoopInTheNextLevel();
        var level = fixture.Loop.Scenes.CurrentScene;
        fixture.Loop.Pause();

        // Act
        fixture.Loop.Resume();
        await Settle(fixture.Loop);

        // Assert
        level.ShouldNotBeNull().SceneFilePath.ShouldBe(NextLevelPath);
        fixture.Loop.Scenes.CurrentScene.ShouldBe(level);
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);

        fixture.Free();
    }

    [TestCase]
    public async Task RestartGame_WhenPausedInALevelTheGameChangedTo_ReloadsThatLevel()
    {
        // Arrange
        var fixture = await CreateLoopInTheNextLevel();
        var level = fixture.Loop.Scenes.CurrentScene;
        fixture.Loop.Pause();

        // Act
        fixture.Loop.RestartGame();
        await Settle(fixture.Loop);

        // Assert
        var restarted = fixture.Loop.Scenes.CurrentScene.ShouldNotBeNull();
        restarted.ShouldNotBe(level);
        restarted.SceneFilePath.ShouldBe(NextLevelPath);

        fixture.Free();
    }

    [TestCase]
    public async Task EndGame_WhenItsSceneFailsInALevelTheGameChangedTo_ReturnsToThatLevel()
    {
        // Arrange
        var fixture = await CreateLoopInTheNextLevel();
        ((GameLoopState)fixture.Loop.States[GameLoop.GameOverState]).Configure("user://gone.tscn");

        // Act
        fixture.Loop.EndGame();
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        fixture.Loop.Scenes.CurrentScene.ShouldNotBeNull().SceneFilePath.ShouldBe(NextLevelPath);

        fixture.Free();
    }

    [TestCase]
    public async Task StartGame_AfterReturningToTheMenuFromAnotherLevel_LoadsTheGameScene()
    {
        // Arrange
        var fixture = await CreateLoopInTheNextLevel();
        fixture.Loop.ReturnToMainMenu();
        await Settle(fixture.Loop);

        // Act
        fixture.Loop.StartGame();
        await Settle(fixture.Loop);

        // Assert
        fixture.Loop.Scenes.CurrentScene.ShouldNotBeNull().SceneFilePath.ShouldBe(GamePath);

        fixture.Free();
    }

    [TestCase]
    public async Task StartGame_WhileTheMenuIsStillLoading_LoadsTheGameSceneAfterIt()
    {
        // Arrange
        var fixture = CreateLoop(currentScene: GamePath);
        await Settle(fixture.Loop);

        // Act: back to playing before the menu has replaced the game's scene.
        fixture.Loop.ReturnToMainMenu();
        fixture.Loop.StartGame();
        await Settle(fixture.Loop);

        // Assert
        StateOf(fixture.Loop).ShouldBe(GameLoop.PlayingState);
        fixture.Loop.Scenes.CurrentScene.ShouldNotBeNull().SceneFilePath.ShouldBe(GamePath);

        fixture.Free();
    }
}
