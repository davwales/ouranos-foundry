# Ouranos Foundry

Game features as separate Rust crates for [Bevy](https://bevy.org). Take only what your game needs.

| Crate | What it does |
|---|---|
| [`ouranos_abilities`](crates/ouranos_abilities) | Cooldowns, charges, held abilities and loadouts |
| [`ouranos_camera`](crates/ouranos_camera) | Camera follow, bounds and shake, in 2D and 3D |
| [`ouranos_combat`](crates/ouranos_combat) | Hitboxes, teams and projectiles, on Avian physics |
| [`ouranos_effects`](crates/ouranos_effects) | Timed effects that stack, tick and wear off |
| [`ouranos_health`](crates/ouranos_health) | Damage, healing, death and revival |
| [`ouranos_interaction`](crates/ouranos_interaction) | What the player can use, and which one they mean |
| [`ouranos_loot`](crates/ouranos_loot) | Weighted, nested loot tables |
| [`ouranos_quests`](crates/ouranos_quests) | Quests, objectives and achievements |
| [`ouranos_reputation`](crates/ouranos_reputation) | Standing with factions, and how it spreads |
| [`ouranos_rng`](crates/ouranos_rng) | Random numbers that never change for a seed |
| [`ouranos_saves`](crates/ouranos_saves) | Save slots that survive crashes and updates |
| [`ouranos_stats`](crates/ouranos_stats) | Numbers with modifiers |
| [`ouranos_worldgen`](crates/ouranos_worldgen) | Seeded worlds, planned once and built in chunks |

For sound, dialogue, character movement, menus and debug tools, see
[which plugins to use](docs/plugins.md).

## Use

```toml
[dependencies]
bevy = "0.20"
ouranos_health = { git = "https://github.com/davwales/ouranos-foundry", branch = "bevy-0.20", features = ["bevy", "serde"] }
```

- **Follow the branch of your Bevy version.** `Cargo.lock` keeps you on one commit until you run
  `cargo update`. All Foundry crates move together.
- **`bevy`** adds the components and the plugin. Without it a crate is plain Rust. Five have no such
  feature: `rng` and `loot` don't need it, `camera` and `interaction` are nothing without Bevy, and
  `combat` has `avian2d` and `avian3d` instead.
- **`serde`** makes the state of a crate saveable, if it has any.

| Bevy | Branch |
|---|---|
| 0.20 | `bevy-0.20` |

To change a crate and a game together, put this in the game's `.cargo/config.toml`, uncommitted:

```toml
[patch."https://github.com/davwales/ouranos-foundry"]
ouranos_health = { path = "../ouranos-foundry/crates/ouranos_health" }
```

## Demos

```bash
Automation/setup.sh   # once
cargo demo effects
```

There is one per feature in [`demos/src/bin/`](demos/src/bin). [`arena`](demos/src/bin/arena.rs)
is a small game out of eight crates, and shows how a game connects them.

## Godot

The Godot version is frozen. Its last release is
[`v4.6.3.29`](https://github.com/davwales/ouranos-foundry/releases/tag/v4.6.3.29), its source is
under that tag, and the `addon` branch still installs it.

## Contributing

Start with [`AGENTS.md`](AGENTS.md), whoever or whatever you are.
