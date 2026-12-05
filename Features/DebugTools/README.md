# DebugTools

An in-game developer console and a watch overlay. Commands and watched values are registered in Core (`DebugCommands`, `DebugWatches`; see [Core](../../Core/README.md#debug-commands)), so any code can add them, including Core and other features, and this feature is the UI that runs and shows them. Both nodes switch themselves off in release builds by default.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `DebugConsole` | CanvasLayer | The autoload. Opens with `ToggleKey` (backtick by default) or `ToggleAction`. Runs commands with history (Up/Down) and Tab completion. Built-ins: `help [command]`, `clear`, `timescale [scale]`. `Submit`, `Print`, `PrintError`, `Clear`, `Open`/`Close`/`Toggle`, `Register(name, description, callable)` for GDScript, `IsEnabled`. Signal `Toggled(open)`. |
| `DebugOverlay` | PanelContainer | A corner panel with every watched value, plus FPS, frame time, draw calls, memory and node count when the `fps` toggle is on. The console creates one, or uses a child overlay. |
| `CommandHistory` | C# class | The console's line history: `Add`, `Previous(current)`, `Next()`, capped at `Capacity`. |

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

## Semantics

- **Input.** The toggle key is matched by physical key, so it's the key left of <kbd>1</kbd> on any layout, and it never ends up in the input line. <kbd>Esc</kbd> also closes the console. While the console is open, its input line takes the keyboard. Code that polls `Input.IsActionPressed` in `_Process` still sees held keys: listen to `Toggled` to suspend player control, or set `PauseWhileOpen` to pause the tree while the console is open. The console runs with `ProcessMode.Always`, so it works in paused games.
- **Completion.** Tab completes command names, and also the values an argument accepts: `on`/`off` for bools and toggles, and enum names. A single match is filled in. With several matches, Tab fills in what they share, and a second Tab lists them.
- **History** keeps the last `MaxHistory` lines (default 50), skipping blanks and immediate repeats. Walking down past the newest line restores what you were typing.
- **Output** keeps the last `MaxLines` lines (default 500). Errors are red.
- **Release builds.** In an export without the debug flag (`OS.IsDebugBuild()` is false), `DebugConsole` and `DebugOverlay` are switched off unless `EnabledInRelease` is set: they stay in the tree, hidden and inert, with `IsEnabled` false. The console builds no UI, ignores its toggle key, runs no commands (`Open` and `Submit` do nothing) and scans no attributes; the overlay reads no values. So `Console.Register(...)` and `Console.Overlay.Watch(...)` keep working in the exported game, registering still costs only a list entry, and game code needs no `#if`. Nothing calls the handlers or getters. `EnabledInRelease` on the console also enables its overlay.
- **Overlay.** It refreshes every `UpdateInterval` seconds (default 0.25), not every frame, and hides itself while it has nothing to show. The `fps` and `watches` toggles switch its two blocks, and `ShowPerformance`/`ShowWatches` set their initial state.

## Extending

- **Another layout or style:** subclass `DebugConsole` and override `BuildUi`, setting `Panel`, `Output` and `Input`. Or restyle them after `base.BuildUi()`.
- **More performance numbers:** subclass `DebugOverlay` and override `FormatPerformance`. Put your overlay under the console, which then uses it instead of creating one.
- **Your own console UI** (a dev menu, a remote shell): call `DebugCommands.Execute(line)` and `DebugCommands.Complete(input)`, and list `DebugCommands.Commands`. Both are engine-free.
