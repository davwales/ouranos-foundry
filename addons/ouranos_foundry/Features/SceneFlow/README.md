# SceneFlow

Scene changes behind transitions with background loading, a splash sequence, and a game loop that runs a game from splash to main menu, play, pause and game over.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `SceneManager` | Node | The autoload that changes scenes: `ChangeScene(path)`, `ChangeSceneToPacked(scene)`, `ReloadCurrentScene()`, `Preload(path)`, `SceneData`, `HoldReveal()`/`ReleaseReveal()`, `IsChanging`, `CurrentScene`, static `Find(tree)`. Signals `SceneChangeStarted`, `LoadProgress`, `SceneChanged`, `SceneChangeFailed`, `SceneChangeFinished`. |
| `SceneTransition` | Node (abstract) | Covers the screen (`Cover`) and shows it again (`Reveal`), both `Task`s. |
| `FadeTransition` | SceneTransition | Fades to `Color` over `Duration`. The default. |
| `AnimationTransition` | SceneTransition | Plays `CoverAnimation`/`RevealAnimation` on an `AnimationPlayer`, for wipes and other transitions made in the editor. |
| `LoadingScreen` | Control | Optional loading screen root: `SetProgress(0..1)` eases its `ProgressBar` toward the load's progress. |
| `SplashSequence` | Control | Shows its child controls one after another with fades; input skips. Signals `SplashStarted(index)`, `Finished`. |
| `GameLoop` | StateMachine | The game's flow, Boot → Splash → MainMenu → Playing ⇄ Paused → GameOver, with `Begin`, `StartGame`, `RestartGame`, `Pause`, `Resume`, `TogglePause`, `EndGame`, `ReturnToMainMenu`. |
| `GameLoopState` | State | A loop state that owns a `Scene`, can pause the tree (`PauseTree`), shows an `Overlay`, and moves on to `NextState` when the scene's root emits `AdvanceSignal`. |

## Usage

### Scene changes

Add `SceneManager.cs` as an autoload (*Project Settings → Globals → Autoload*) named e.g. `Scenes`. Don't name it `SceneManager`: Godot rejects autoloads named like a global class. Then:

```csharp
var scenes = GetNode<SceneManager>("/root/Scenes");   // or SceneManager.Find(GetTree())
scenes.ChangeScene("res://levels/forest.tscn");        // fade out, load in the background, fade in
scenes.Preload("res://levels/cave.tscn");              // start loading the next level early
scenes.ReloadCurrentScene();                           // retry
```

```gdscript
Scenes.ChangeScene("res://levels/forest.tscn", null, {})   # GDScript passes every argument
Scenes.LoadProgress.connect(func(path, progress): print(progress))
```

To configure it (a loading screen, another transition), make the autoload a scene instead of the script: a `SceneManager` root, optionally with a `FadeTransition` or `AnimationTransition` child, saved as e.g. `scenes.tscn` and registered as the autoload. A `.cs` autoload can't be configured in the inspector.

### Passing data and holding the reveal

Pass a dictionary with a change, and the new scene reads it from `SceneData`, as early as `_Ready`. A scene that isn't ready to be seen yet holds the reveal:

```csharp
scenes.ChangeScene("res://levels/cave.tscn", data: new() { ["spawn"] = "east_door" });

// In the new scene:
public override async void _Ready()
{
    var scenes = SceneManager.Find(GetTree());
    if (scenes is not null && scenes.SceneData.TryGetValue("spawn", out var spawn))
    {
        MovePlayerTo(spawn.AsString());   // skipped when the scene is run on its own
    }

    scenes?.HoldReveal();              // stay covered…
    await GenerateWorld();
    scenes?.ReleaseReveal();           // …until the world exists
}
```

### Splash screens

Make a scene with a `SplashSequence` root that fills the screen, and add a child control per splash: a `TextureRect` with a logo, a `Label`, a whole sub-scene. Set `NextScene` to the main menu, or leave it empty when a `GameLoop` runs the game.

### Game loop

Create a scene with a `GameLoop` root, fill in its scenes and register it as an autoload named e.g. `Game`:

| Export | State | Notes |
|--------|-------|-------|
| `SplashScene` | Splash | Its root's `Finished` signal moves on to MainMenu (or Playing without a menu). |
| `MainMenuScene` | MainMenu | |
| `GameScene` | Playing | |
| `PauseMenuScene` | Paused | Shown on top of the paused game. |
| `GameOverScene` | GameOver | |

Then drive it from your menus and gameplay:

```csharp
var game = GetNode<GameLoop>("/root/Game");
game.StartGame();          // from the main menu or game over
game.EndGame();            // when the player dies
game.RestartGame();        // from the pause menu or game over: a fresh game scene
game.ReturnToMainMenu();
game.StateChanged += (from, to) => ...;
```

`PauseAction` (`ui_cancel`, i.e. Escape) pauses and resumes while playing. The loop uses a `SceneManager` child if it has one (add one to configure loading and transitions), else a `SceneManager` autoload listed before it, else it creates one.

## Semantics

- **A change** emits `SceneChangeStarted`, covers the screen, waits for the threaded load (emitting `LoadProgress`), swaps the scene, emits `SceneChanged` while still covered, reveals, and emits `SceneChangeFinished`. `IsChanging` is true until the reveal ends.
- **Scene data:** `SceneData` is what was passed to the change that produced the current scene, or empty. It is set just before the new scene enters the tree, `ReloadCurrentScene` passes it on (a retry enters by the same door), and a failed change leaves it alone. Changes made by a `GameLoop` state pass none; call `loop.Scenes.ChangeScene(path, data: …)` for those that need it.
- **Holding the reveal:** `HoldReveal()` works from the moment the new scene enters the tree until the reveal starts (its `_Ready`, or a `SceneChanged` handler) and returns false at any other time, so a scene run on its own with F6 needs no special case. The transition and the loading screen stay up until `ReleaseReveal()` has been called once per hold. Holds end with their scene: if it is freed or replaced, the change finishes. `SceneChangeFinished` is the signal that the reveal is over.
- **One change at a time.** `ChangeScene` returns false and changes nothing while another change runs (it pushes a warning), when the path isn't a resource, or when the manager isn't in the tree. A resource that fails to load or isn't a scene emits `SceneChangeFailed` after revealing the current scene again. To change again as soon as possible, wait for `SceneChangeFinished`: every change that started emits it, failed or not.
- **Transitions can't strand a change.** A transition outside the tree (say, freed with the outgoing scene) is skipped, one that leaves the tree part-way is abandoned, and a `Reveal` that throws is logged; the change still ends. Keep a transition that should cover the whole change outside the scenes being swapped, e.g. as the manager's child.
- **Paths** may be `res://` or `uid://` (what file exports store). Signals report the `res://` path.
- **Loading screen:** shown above the transition once a load has run for `LoadingScreenDelay` (0.2 s), then kept for at least `MinimumLoadingScreenTime` (0.5 s) so it doesn't flash. With a delay of 0 it shows on every change.
- **`SceneContainer`:** set it to swap scenes as children of that node instead of replacing the tree's current scene, so a HUD or a persistent world root around it stays.
- **Pausing:** `SceneManager` and `GameLoop` run with `ProcessMode.Always`, so transitions play and the pause menu works while the tree is paused. Overlays inherit it from the loop.
- **Splash timing:** each splash fades in for `FadeDuration`, holds for `Duration` and fades out. Skipping fades the current splash out from its current opacity; `SkipAll()` ends the sequence. Without children it finishes on its first frame.
- **Boot:** the loop starts in Boot and, a frame later, looks at the current scene. If it belongs to a state (you ran a level with F6), it enters that state without reloading. If it's the project's main scene, or there is none, it goes to the start state: `StartState`, else the first state with a scene. Any other scene leaves it in Boot, so running an unrelated test scene isn't taken over; call `Begin()` to start the flow from code.
- **States:** entering a `GameLoopState` asks for its `Scene`, unless that scene is already current, so Paused → Playing doesn't reload the game. A scene no state names, such as a level 2 opened from Playing with `loop.Scenes.ChangeScene`, belongs to the state it was opened in: pausing and resuming, or `RestartGame`, stays in level 2. `Resume` returns to the state that was paused. `Pause` works only from Playing (override `CanPause`). Leaving a pausing state, or freeing the loop while in one, unpauses the tree.
- **The loop's state and scene stay in step.** A state entered while a scene change is still running (Start pressed while the menu fades in) gets its scene as soon as that change ends. If a state's scene can't be loaded, the loop pushes a warning and returns to the state that owns the scene still on screen, or to Boot.

## Extending

- **Custom flow:** give the `GameLoop` your own state children (`GameLoopState`s for scenes, plain `State`s for logic): a Cutscene, a Shop, a LevelSelect. The convenience methods use the default names (`GameLoop.PlayingState`, …); use `TransitionTo(name)` for yours. A `Boot` state is added if you don't have one.
- **Custom transitions:** subclass `SceneTransition` and implement `Cover`/`Reveal`, or build one in the editor with an `AnimationTransition`. Pass one to a single change with `ChangeScene(path, transition)`, or make it the manager's child to use it for every change.
- **Custom loading screen:** any scene works; subclass `LoadingScreen` and override `SetProgress` to show progress your own way, or connect to `LoadProgress` from GDScript.
- **Scene setup per state:** override `GameLoopState.OnSceneReady(scene)` to wire the loaded scene (call the base method to keep `AdvanceSignal`).
- **Boot rules:** override `GameLoop.ResolveBootState(currentScene)`.
