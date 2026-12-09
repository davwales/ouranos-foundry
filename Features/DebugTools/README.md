# DebugTools

An in-game developer console and a watch overlay. Commands and watched values are registered in Core (`DebugCommands`, `DebugWatches`; see [Core](../../Core/README.md#debug-commands)), so any code can add them, including Core and other features, and this feature is the UI that runs and shows them. Both nodes switch themselves off in release builds by default.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `DebugConsole` | CanvasLayer | The autoload. Opens with `ToggleKey` (backtick by default) or `ToggleAction`. Runs commands with history (Up/Down) and Tab completion. Built-ins: `help [command]`, `clear`, `timescale [scale]`. `Submit`, `Print`, `PrintError`, `Clear`, `Open`/`Close`/`Toggle`, `SetFontSize`, `Register(name, description, callable)` for GDScript, `IsEnabled`. Signal `Toggled(open)`. |
| `DebugOverlay` | PanelContainer | A corner panel with every watched value, plus FPS, frame time, draw calls, memory and node count when the `fps` toggle is on. The console creates one, or uses a child overlay, and moves it below itself while open. |
| `CommandHistory` | C# class | The console's line history: `Add`, `Previous(current)`, `Next()`, capped at `Capacity`. |
| `DebugFont` | Static utility | The debug UI's monospace font, and `AutoSize(viewportHeight)`: the text size that suits a viewport. |

## Usage

1. Add `DebugConsole.cs` as an autoload (*Project Settings → Globals → Autoload*), named e.g. `Console`. The name can't be `DebugConsole`, because Godot doesn't allow an autoload to share its name with a global class.
2. Register commands and watches from your nodes, passing the node as the owner so they go away with it:

```csharp
public override void _Ready()
{
    DebugCommands.Register(this, "give", "Give an item.", (string item, int count = 1) => inventory.Add(item, count));
    DebugCommands.Register(this, "teleport", "Move the player.", (Vector2 to) => player.Position = to);
    DebugCommands.RegisterToggle(this, "god", "Invulnerability.", health.SetInvulnerable, health.IsInvulnerable);
    DebugWatches.Watch(this, "HP", () => health.CurrentHealth);
}
```

3. Run the game, press <kbd>`</kbd> and type `give "iron sword" 2`. `help` lists every command and `help give` shows `give <item> [count]`.

For static commands, mark the method and the console finds it when it starts:

```csharp
[DebugCommand("noclip", "Walk through walls.")]
private static void NoClip(bool enabled)
{
    Player.Current.NoClip = enabled;
}
```

From GDScript, register methods through the autoload. Arguments arrive as ints, floats, bools or strings, and a returned value is printed. Pass methods rather than lambdas: Godot can't call a GDScript lambda from C#.

```gdscript
func _ready() -> void:
	Console.Register("spawn", "Spawn enemies: spawn <count>.", spawn)
	Console.Overlay.Watch("Gold", get_gold)

func spawn(count: int) -> void:
	...

func get_gold() -> int:
	return gold
```

The exports (`FontSize`, `Height`, `PauseWhileOpen`, …) can't be set on a script autoload. To change one, save a scene whose root is a `DebugConsole` and autoload the scene instead.

## Semantics

- **Keyboard.** The toggle key is matched by physical key, so it's the key left of <kbd>1</kbd> on any layout, and it never ends up in the input line. <kbd>Esc</kbd> also closes the console. While the console is open, the keyboard is the console's:
  - **Key events** go to the input line, and the console swallows the ones a text field ignores (a bare <kbd>Shift</kbd>, key releases, F-keys). None reaches `_UnhandledKeyInput` or `_UnhandledInput`, so typing a capital letter can't fire an action bound to Shift. Mouse and gamepad events are left alone.
  - **Polling** can't be intercepted: `Input.IsActionPressed` and `IsActionJustPressed` see every held key whoever handled the event. Code that polls asks `TextInputFocus.IsTyping(this)` ([Core](../../Core/README.md#text-input-focus)) and skips its input while that is true. `InputHandlerComponent` already does, so characters built on it stand still while you type.
  - If a click takes the focus away from the input line, the next key press gives it back.
  - `Toggled(open)` and `PauseWhileOpen` (pause the tree while open) remain for games that want more than that. The console runs with `ProcessMode.Always`, so it works in paused games.
- **Size.** Everything is sized from the text size: padding, the input line, the overlay. `FontSize = 0` (the default) derives it from the viewport's height, from 14 px at 630 px and above down to 8 px, so a 320x180 game stretched over the window (`stretch/mode = viewport`) gets a console that fits, with about 60 characters to a line. `Height` is a share of the screen, and on a small viewport the panel grows past it to keep `MinVisibleLines` (6) lines of output in view. Both follow the viewport when it is resized. Set `FontSize`, or call `SetFontSize`, to pick a size yourself. The console draws inside the game's viewport, so with `stretch/mode = viewport` its text is scaled up with the game and can't be finer than the game's own pixels.
- **Completion.** Tab completes command names, and also the values an argument accepts: `on`/`off` for bools and toggles, and enum names. A single match is filled in. With several matches, Tab fills in what they share, and a second Tab lists them.
- **History** keeps the last `MaxHistory` lines (default 50), skipping blanks and immediate repeats. Walking down past the newest line restores what you were typing.
- **Output** keeps the last `MaxLines` lines (default 500). Errors are red.
- **Release builds.** In an export without the debug flag (`OS.IsDebugBuild()` is false), `DebugConsole` and `DebugOverlay` are switched off unless `EnabledInRelease` is set: they stay in the tree, hidden and inert, with `IsEnabled` false. The console builds no UI, ignores its toggle key, runs no commands (`Open` and `Submit` do nothing) and scans no attributes; the overlay reads no values. So `Console.Register(...)` and `Console.Overlay.Watch(...)` keep working in the exported game, registering still costs only a list entry, and game code needs no `#if`. Nothing calls the handlers or getters. `EnabledInRelease` on the console also enables its overlay.
- **Overlay.** It refreshes every `UpdateInterval` seconds (default 0.25), not every frame, and hides itself while it has nothing to show. Its text size follows the console's, or its own `FontSize` when used alone. The `fps` and `watches` toggles switch its two blocks, and `ShowPerformance`/`ShowWatches` set their initial state.

## Extending

- **Another layout or style:** subclass `DebugConsole` and override `BuildUi`, setting `Panel`, `Output` and `Input`. Or restyle them after `base.BuildUi()`. Sizes (font size, padding, panel height) are applied afterwards by `ApplyLayout(fontSize)`, which runs again on every resize: override it to size things your own way.
- **More performance numbers:** subclass `DebugOverlay` and override `FormatPerformance`. Put your overlay under the console, which then uses it instead of creating one.
- **Your own console UI** (a dev menu, a remote shell): call `DebugCommands.Execute(line)` and `DebugCommands.Complete(input)`, and list `DebugCommands.Commands`. Both are engine-free.
