# Ouranos.Foundry

Shared Godot C# library for building games. Features are self-contained vertical slices that consuming projects can use independently. Licensed under [MIT](LICENSE).

## Quick Start

1. **Prerequisites:** Godot 4.6.x (.NET build), .NET 10 SDK, git-lfs
2. **Set up** the clone: `Automation/setup.sh` (restores .NET tools and installs the git hooks)
3. **Open** `project.godot` in the Godot editor
4. **Run** a demo: open a scene under `Demos/` and press F6, or press F5 for the main scene
5. **New feature?** Copy `Templates/Feature/` → `addons/ouranos_foundry/Features/YourName/` and follow its `_README.md`

## Features

| Feature | Summary |
|---------|---------|
| [Abilities](addons/ouranos_foundry/Features/Abilities/README.md) | Abilities with costs, charges, cooldowns and held (charged) activations, loadout slots, an ability bar and a standalone cooldown node |
| [Audio](addons/ouranos_foundry/Features/Audio/README.md) | Pooled sound effects with polyphony limits, crossfading music and playlists, saved bus volumes |
| [Camera](addons/ouranos_foundry/Features/Camera/README.md) | Camera follow with dead zone and look-ahead, trauma shake and level bounds for 2D and 3D |
| [CharacterControllers](addons/ouranos_foundry/Features/CharacterControllers/README.md) | 2D character controller with swappable movement profiles (vector, kinetic, grid, rail, platformer) and an input abstraction |
| [Combat](addons/ouranos_foundry/Features/Combat/README.md) | Hitboxes, hurtboxes and swept projectiles for 2D and 3D with teams, a hit payload and invulnerability windows |
| [DebugTools](addons/ouranos_foundry/Features/DebugTools/README.md) | In-game console with typed commands, history and completion, shared toggles and a watch overlay |
| [Dialogue](addons/ouranos_foundry/Features/Dialogue/README.md) | Branching dialogue in a Yarn-style script, with a runner, variables and conditions, and a typewriter dialogue box |
| [Health](addons/ouranos_foundry/Features/Health/README.md) | Health component with HUD bar, hearts, floating and grouped UI monitors |
| [Interaction](addons/ouranos_foundry/Features/Interaction/README.md) | Interactables, an interactor with focus by priority and distance, hold-to-use, and an input prompt, for 2D and 3D |
| [LootTables](addons/ouranos_foundry/Features/LootTables/README.md) | Weighted, deterministic, nestable loot tables as Godot resources |
| [Persistence](addons/ouranos_foundry/Features/Persistence/README.md) | Save slots for any `ISaveable`: atomic, versioned JSON files with migrations |
| [ProceduralGeneration](addons/ouranos_foundry/Features/ProceduralGeneration/README.md) | Seeded world blueprint and on-demand chunk generation pipeline |
| [Quests](addons/ouranos_foundry/Features/Quests/README.md) | Quests with count and reach objectives driven by events, achievements on the same progress logic, a quest log and saving |
| [Reputation](addons/ouranos_foundry/Features/Reputation/README.md) | Standing per scope (region, faction, town, character) with inheritance along the scope tree, pinned scopes, named tiers and inspector conditions |
| [SceneFlow](addons/ouranos_foundry/Features/SceneFlow/README.md) | Scene changes with transitions and background loading, splash screens, and a pausable game loop |
| [StatusEffects](addons/ouranos_foundry/Features/StatusEffects/README.md) | Timed, ticking and stacking buffs and debuffs with a buff bar |
| [StateMachine](addons/ouranos_foundry/Core/README.md#state-machine) (Core) | `StateMachine`/`State` nodes, debug labels and a pure C# `StateMachine<TState>` |
| [Stats](addons/ouranos_foundry/Core/README.md#stats) (Core) | `StatBlock` with base values, ordered add/percent/multiply/override modifiers by source, and clamping |
| [EventBus](addons/ouranos_foundry/Core/README.md#event-bus) (Core) | Typed, global publish/subscribe with node-owned subscriptions and a GDScript signal bridge |
| [DebugCommands](addons/ouranos_foundry/Core/README.md#debug-commands) (Core) | Global registries of debug commands, toggles and watches that any code can add to |
| [TextInputFocus](addons/ouranos_foundry/Core/README.md#text-input-focus) (Core) | Tells gameplay that polls `Input` when the keyboard is busy typing text |

## Using Foundry in your game

Foundry ships as source in a Godot addon folder, `addons/ouranos_foundry/`. Godot only registers C# node and resource scripts that are compiled into the game's own assembly, so there is no NuGet package. Your game's `.csproj` picks up the addon's `.cs` files automatically.

**Requirements**

- A Godot .NET editor whose version matches the release (see [Versioning](#versioning)).
- A C# project targeting `net10.0`. Foundry uses C# 14 features, so an older target framework also needs `<LangVersion>14</LangVersion>`.
- You don't need global usings or `<Nullable>enable</Nullable>`. The addon files carry their own `using` and `#nullable` directives.

**Install as a git submodule** (recommended, since it makes upgrades easy):

```sh
git submodule add -b addon https://github.com/davwales/ouranos-foundry.git addons/ouranos_foundry
git -C addons/ouranos_foundry checkout addon-v4.6.3.0   # pin a release
git add addons/ouranos_foundry && git commit -m "chore: add Ouranos.Foundry 4.6.3.0"
```

The `addon` branch contains only the addon folder, so no demos, tests or project files end up in your game.

**Or install from a release zip.** Download `ouranos_foundry-v<version>.zip` from the [releases page](https://github.com/davwales/ouranos-foundry/releases) and extract it into your project root. It contains `addons/ouranos_foundry/`.

**Then** build the C# project (`dotnet build`, or **Build** in the editor). Foundry's nodes (`HealthComponent`, `LootTableRoller`, `WorldGenerator`, …) now appear in the **Create New Node** dialog, and its resources in **New Resource**. You don't need to enable anything under *Project Settings → Plugins*.

**Upgrading.** Read the [release notes](https://github.com/davwales/ouranos-foundry/releases) first; breaking changes are titled `feat!:` or `fix!:`. Then move the submodule to the new tag (`git -C addons/ouranos_foundry fetch --tags && git -C addons/ouranos_foundry checkout addon-v<version>`), or delete the folder and extract the new zip.

**Known limitation.** Godot keeps one flat registry of global class names. A class in your game with the same name as a Foundry class (for example, your own `HealthComponent`) conflicts with it, even in a different namespace. Rename your class if that happens.

### Versioning

A release version is `<Godot version>.<N>`: `4.6.3.0` is the first Foundry release built and tested against Godot 4.6.3, and `4.6.3.1` the next. Pick the newest release whose first three parts match your editor. The version number can't express Foundry's own breaking changes, so their PRs use a Conventional Commit `!` title (`feat!: …`), which appears in the release notes.

Releases are automatic. The release workflow runs once a day on `main` (or on demand with `gh workflow run release.yml`). If anything under `addons/ouranos_foundry/` changed since the last release, or the Godot version changed, it runs CI and then publishes the next version (`Automation/next-version.sh` bumps `N`, or starts at `.0` for a new Godot version). A release consists of a `v<version>` tag, the `addon` branch with an `addon-v<version>` tag, and a GitHub release with generated notes and the zip. Every PR already builds both and installs them into a generated Godot game (`Automation/consumer-smoke.sh`), so a release can't ship an addon that doesn't build.

## Project Layout

```
addons/ouranos_foundry/ # The addon: everything consumers get
  Features/<Name>/      # Self-contained vertical slice: Nodes/, Resources/, Types/, Utils/, README.md
  Core/                 # Shared across features: Attributes/, Resources/, Types/, Utils/
  Assets/               # Editor icons
Demos/<Name>/           # Runnable demo scenes (not library code, not shipped to consumers)
Templates/Feature/      # Starting point for new features (not shipped)
Tests/                  # GdUnit4 test project; suites live in Tests/Suites/ (mirrors source)
```

## Commands

```sh
Automation/setup.sh                                                       # one-time: tools + git hooks
dotnet build OuranosFoundry.sln
GODOT_BIN=/path/to/Godot dotnet test Tests --settings Tests/.runsettings   # all tests
./Automation/format.sh                                                    # format everything
```

Suites that don't create Godot objects run without `GODOT_BIN`.

## Contributing

Thanks for stopping by, and a genuine thank-you to everyone who has sent a fix my way. Foundry is a personal project that I build for my own games, though, and I can't give pull requests the attention they deserve. So I'm not accepting contributions.

The good news is that you don't need my permission to make it yours. Fork it, bend it to fit your game, and keep whatever is useful. If it saves you an afternoon, that's the best contribution I could ask for.
