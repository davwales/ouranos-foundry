# Ouranos Foundry

[![Following released Bevy versions](https://img.shields.io/badge/Bevy%20tracking-released%20version-lightblue)](https://bevy.org/learn/quick-start/plugin-development/#main-branch-tracking)

Game features as separate Rust crates for [Bevy](https://bevy.org). Take only what your game needs.

| Crate | What it does | For Bevy 0.20 |
|---|---|---|
| [`ouranos_abilities`](crates/ouranos_abilities) | Cooldowns, charges, held abilities and loadouts | 0.1 |
| [`ouranos_camera`](crates/ouranos_camera) | Camera follow, bounds and shake, in 2D and 3D | 0.1 |
| [`ouranos_combat`](crates/ouranos_combat) | Hitboxes, teams and projectiles, on Avian physics | 0.1 |
| [`ouranos_effects`](crates/ouranos_effects) | Timed effects that stack, tick and wear off | 0.1 |
| [`ouranos_grid`](crates/ouranos_grid) | Walking from cell to cell, never two in one | 0.1 |
| [`ouranos_health`](crates/ouranos_health) | Damage, healing, death and revival | 0.1 |
| [`ouranos_interaction`](crates/ouranos_interaction) | What the player can use, and which one they mean | 0.1 |
| [`ouranos_inventory`](crates/ouranos_inventory) | Slots that hold stacks of items | 0.1 |
| [`ouranos_loot`](crates/ouranos_loot) | Weighted, nested loot tables | 0.1 |
| [`ouranos_quests`](crates/ouranos_quests) | Quests, objectives and achievements | 0.2 |
| [`ouranos_reputation`](crates/ouranos_reputation) | Standing with factions, and how it spreads | 0.1 |
| [`ouranos_rng`](crates/ouranos_rng) | Random numbers that never change for a seed | 0.1 |
| [`ouranos_saves`](crates/ouranos_saves) | Save slots that survive crashes and updates | 0.1 |
| [`ouranos_stats`](crates/ouranos_stats) | Numbers with modifiers | 0.1 |
| [`ouranos_worldgen`](crates/ouranos_worldgen) | Seeded worlds, planned once and built in chunks | 0.1 |

## Use

```toml
[dependencies]
bevy = "0.20"
ouranos_health = { git = "https://github.com/davwales/ouranos-foundry", branch = "bevy-0.20", version = "0.1", features = ["bevy", "serde"] }
```

- **Follow the branch of your Bevy version.** `Cargo.lock` keeps you on one commit until you run
  `cargo update`. All Foundry crates move together.
- **Name the version too.** Each crate has its own, and follows
  [SemVer](https://doc.rust-lang.org/cargo/reference/semver.html). From 0.1 to 0.2 your code may have
  to change, and `cargo update` then stops with an error until you ask for 0.2.
- **`bevy`** adds the components and the plugin. Without it a crate is plain Rust. Five have no such
  feature: `rng` and `loot` don't need it, `camera` and `interaction` are nothing without Bevy, and
  `combat` has `avian2d` and `avian3d` instead.
- **`serde`** makes the state of a crate saveable, if it has any.

To change a crate and a game together, put this in the game's `.cargo/config.toml`, uncommitted:

```toml
[patch."https://github.com/davwales/ouranos-foundry"]
ouranos_health = { path = "../ouranos-foundry/crates/ouranos_health" }
```

## Demos

```bash
scripts/setup.sh      # once
cargo demo effects
```

The first one builds all of Bevy, which takes a few minutes. After that they start in seconds.

There is one per feature in [`demos/src/bin/`](demos/src/bin). [`arena`](demos/src/bin/arena.rs)
is a small game out of nine crates, and shows how a game connects them.

| `arena` | `combat` |
|---|---|
| ![A fight in the arena](docs/images/arena.webp) | ![Teams, a sword, arrows and spikes](docs/images/combat.webp) |
| **`camera_3d`** | **`worldgen`** |
| ![The camera above a 3D scene](docs/images/camera_3d.webp) | ![A town with roads in a forest](docs/images/worldgen.webp) |

## Godot

The Godot version is frozen. Its last release is
[`v4.6.3.29`](https://github.com/davwales/ouranos-foundry/releases/tag/v4.6.3.29), its source is
under that tag, and the `addon` branch still installs it.

## Contributing

This is a personal project. Use the crates if they help you, and fork them if you need something else,
but pull requests from others aren't reviewed. [`CONTRIBUTING.md`](CONTRIBUTING.md) says how changes
are made here, and [`docs/crates.md`](docs/crates.md) how a crate is built.

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.
