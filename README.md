# Ouranos.Foundry addon

Reusable game features for Godot 4 C#: genre- and perspective-agnostic, and they work with zero configuration.

| Feature | Summary |
|---------|---------|
| [Abilities](Features/Abilities/README.md) | Abilities with costs, charges, cooldowns and held (charged) activations, loadout slots, an ability bar and a standalone cooldown node |
| [Audio](Features/Audio/README.md) | Pooled sound effects with polyphony limits, crossfading music and playlists, saved bus volumes |
| [Camera](Features/Camera/README.md) | Camera follow with dead zone and look-ahead, trauma shake and level bounds for 2D and 3D |
| [CharacterControllers](Features/CharacterControllers/README.md) | 2D character controller with swappable movement profiles (vector, kinetic, grid, rail, platformer) and an input abstraction |
| [Combat](Features/Combat/README.md) | Hitboxes, hurtboxes and swept projectiles for 2D and 3D with teams, a hit payload and invulnerability windows |
| [DebugTools](Features/DebugTools/README.md) | In-game console with typed commands, history and completion, shared toggles and a watch overlay |
| [Dialogue](Features/Dialogue/README.md) | Branching dialogue in a Yarn-style script, with a runner, variables and conditions, and a typewriter dialogue box |
| [Health](Features/Health/README.md) | Health component with HUD bar, hearts, floating and grouped UI monitors |
| [Interaction](Features/Interaction/README.md) | Interactables, an interactor with focus by priority and distance, hold-to-use, and an input prompt, for 2D and 3D |
| [LootTables](Features/LootTables/README.md) | Weighted, deterministic, nestable loot tables as Godot resources |
| [Persistence](Features/Persistence/README.md) | Save slots for any `ISaveable`: atomic, versioned JSON files with migrations |
| [ProceduralGeneration](Features/ProceduralGeneration/README.md) | Seeded world blueprint and on-demand chunk generation pipeline |
| [Quests](Features/Quests/README.md) | Quests with count and reach objectives driven by events, achievements on the same progress logic, a quest log and saving |
| [Reputation](Features/Reputation/README.md) | Standing per scope (region, faction, town, character) with inheritance along the scope tree, pinned scopes, named tiers and inspector conditions |
| [SceneFlow](Features/SceneFlow/README.md) | Scene changes with transitions and background loading, splash screens, and a pausable game loop |
| [StatusEffects](Features/StatusEffects/README.md) | Timed, ticking and stacking buffs and debuffs with a buff bar |
| [StateMachine](Core/README.md#state-machine) (Core) | `StateMachine`/`State` nodes, debug labels and a pure C# `StateMachine<TState>` |
| [Stats](Core/README.md#stats) (Core) | `StatBlock` with base values, ordered add/percent/multiply/override modifiers by source, and clamping |
| [EventBus](Core/README.md#event-bus) (Core) | Typed, global publish/subscribe with node-owned subscriptions and a GDScript signal bridge |
| [DebugCommands](Core/README.md#debug-commands) (Core) | Global registries of debug commands, toggles and watches that any code can add to |
| [TextInputFocus](Core/README.md#text-input-focus) (Core) | Tells gameplay that polls `Input` when the keyboard is busy typing text |

## Requirements

- A Godot .NET editor matching the first three parts of the release version. Release `4.6.3.N` targets Godot 4.6.3.
- A C# project targeting `net10.0`, or an older target with `<LangVersion>14</LangVersion>`.

## Installing

Keep this folder at `res://addons/ouranos_foundry/`, because the editor icons are referenced by that path. Then build the C# project. No plugin needs enabling.

See the [main README](https://github.com/davwales/ouranos-foundry#using-foundry-in-your-game) for submodule and zip installation, and the [releases page](https://github.com/davwales/ouranos-foundry/releases) for release notes.

## License

[MIT](LICENSE)
