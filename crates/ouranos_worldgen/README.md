# ouranos_worldgen

Seeded worlds, planned once and built in chunks as someone walks through them. The crate has the two
parts that are hard to get right: a plan of regions, towns and roads, and the loading of chunks. What
a chunk is made of is up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use bevy_transform::prelude::*;
use glam::IVec2;
use ouranos_worldgen::{
    BadRules, BiomeRules, ChunkGrid, ChunkLoader, ChunkPos, ChunkWorld, CurrentWorld, WorldPlan,
    WorldRules, WorldgenPlugin,
};

#[derive(Clone, Copy)]
enum Biome {
    Forest,
    Desert,
}

enum Tile {
    Sea,
    Grass,
    Sand,
    Road,
    Street,
}

/// What every chunk is made from.
struct Land {
    plan: WorldPlan<Biome>,
}

impl Land {
    fn new(seed: u64) -> Result<Self, BadRules> {
        let rules = WorldRules {
            size: 2000,
            regions: 12,
            biomes: vec![
                BiomeRules { weight: 2.0, ..BiomeRules::new(Biome::Forest) },
                BiomeRules { towns: 0..=1, ..BiomeRules::new(Biome::Desert) },
            ],
            ..WorldRules::default()
        };
        Ok(Self { plan: WorldPlan::new(seed, &rules)? })
    }

    fn tile(&self, at: IVec2) -> Tile {
        let Some(biome) = self.plan.biome_at(at) else {
            return Tile::Sea; // Outside the world.
        };
        if self.plan.town_at(at).is_some() {
            Tile::Street
        } else if self.plan.road_at(at, 1).is_some() {
            Tile::Road
        } else {
            match biome {
                Biome::Forest => Tile::Grass,
                Biome::Desert => Tile::Sand,
            }
        }
    }
}

#[derive(Component)]
struct Tiles(Vec<Tile>);

impl ChunkWorld for Land {
    type Chunk = Tiles;

    // Runs on another thread, so the game never waits for it.
    fn generate(&self, at: ChunkPos, grid: &ChunkGrid) -> Tiles {
        Tiles(grid.tiles(at).map(|tile| self.tile(tile)).collect())
    }
}

fn new_game(mut commands: Commands) -> Result {
    commands.insert_resource(CurrentWorld::new(Land::new(42)?));
    commands.spawn((ChunkLoader { radius: 4 }, Transform::default())); // The player.
    Ok(())
}

fn draw(chunks: Query<(Entity, &Tiles), Added<Tiles>>) {
    for (chunk, tiles) in &chunks {
        // Give the entity a picture, a mesh, colliders, children.
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Chunks of 32 by 32 tiles, each 16 wide.
    let grid = ChunkGrid::new_2d(32, 16.0)?;
    App::new()
        .add_plugins(WorldgenPlugin::<Land>::new(grid))
        .add_systems(Startup, new_game)
        .add_systems(Update, draw);
    Ok(())
}
```

## Pieces

The plan is plain Rust:

| Type | For |
|---|---|
| `WorldRules`, `BiomeRules` | What a world is planned by: its size, regions, biomes, towns and roads. |
| `WorldPlan` | Where everything is: `regions()`, `towns()`, `roads()`. |

Its `region_at`, `biome_at`, `town_at` and `road_at` say what is at a tile. They are quick enough to
ask for every tile of a chunk, however large the world is.

The chunks need the `bevy` feature, except for the first row:

| Type | For |
|---|---|
| `ChunkGrid`, `ChunkPos` | From tiles to chunks to positions in the world, and back. The grid is a resource. |
| `ChunkWorld` | Makes a chunk. The game implements it for its world. |
| `CurrentWorld` | Holds that world. A resource. |
| `ChunkLoader` | Goes on what chunks are loaded around. A component. |
| `Chunks` | Finds the entity of a chunk, and knows when `all_loaded()`. A resource. |
| `ChunkMessage` | Which chunk was loaded or unloaded. |
| `WorldgenPlugin` | Loads and unloads, in `PreUpdate`. |

- **A new game** inserts a `CurrentWorld`. Inserting another replaces every chunk, and removing it
  clears them all.
- **A loading screen** stays until `chunks.all_loaded()`.
- **A 3D world** is a `ChunkGrid::new_3d`: chunks lie on the ground, and a tile's `y` goes along Z.
- **A place that has to stay loaded** while the player is away is an entity with a `ChunkLoader`.
- **A chunk of several components** is a tuple: `type Chunk = (Tiles, Ruins)`.
- **Without regions and towns,** as in a world of endless noise, use the chunks and leave the plan.

## Semantics

### The plan

- **The same seed and rules give the same world,** on every machine. Every place and every distance
  is a whole number.
- **Changing a rule makes another world.** So does an update of the game that changes one.
- **A region** is every tile that is nearer to its centre than to any other centre.
- **A town** has its middle in its own region and all of it in the world. It keeps `town_distance`
  tiles away from the next one, edge to edge.
- **Roads** join the towns of each region, and main roads join the regions by their largest towns.
  Every town can be reached. A road may pass through another town on its way.
- **Where there is no room,** there are fewer regions or towns. Rules that make no sense are an error.
- **Outside the world** every question gives `None`.

### The chunks

- **An entity for each chunk** has its `ChunkPos`, a `Transform` at its first tile, and what
  `generate` returned. Things that belong to a chunk are its children, and go when it goes. If only
  they have a picture, put `#[require(Visibility)]` on the chunk's component.
- **A loader** loads a square: `radius` chunks in every direction from the one it is in. The ring
  around that square is not loaded, but stays if it is there. So going back and forth over a border
  does nothing. Loaders may overlap.
- **Order in one step:** first chunks are unloaded, then the finished ones are loaded, then new ones
  are begun, nearest first. At most `in_flight` chunks are being made, 8 unless the plugin is told
  otherwise.
- **It runs in `PreUpdate`,** once a frame, also while time is paused. A chunk that arrives can be
  drawn in `Update` before anyone sees it. Have a system of your own in `PreUpdate`? Run it after
  `WorldgenSystems`.
- **When you read `Unloaded`, the entity is gone.** To look at a chunk one last time, observe
  `On<Remove, Tiles>`.
- **A chunk that you despawn** is `Unloaded` on the next step, and then made again if a loader
  still wants it. That is also the way to rebuild a single one.
- **A replaced world** takes its unfinished chunks with it. None of them arrives late.
- **A loader whose position isn't a number** loads nothing, as if it weren't there.

## Things of your own

Work them out once, from the plan, and let each chunk pick what lies in it. Everything random starts
from the seed and a number of its own, so that one use never disturbs another.

```rust
use glam::IVec2;
use ouranos_rng::{Draw, SeededRng};
use ouranos_worldgen::{BiomeRules, ChunkGrid, ChunkPos, WorldPlan, WorldRules};

const RUINS: u64 = 1;
const NAMES: u64 = 2;

struct Land {
    plan: WorldPlan<&'static str>,
    ruins: Vec<IVec2>,
}

impl Land {
    /// Some towns have a ruin a short walk to the east.
    fn new(plan: WorldPlan<&'static str>) -> Self {
        let mut rng = SeededRng::new(plan.seed(), RUINS);
        let mut ruins = Vec::new();
        for town in plan.towns() {
            if rng.chance(0.5) {
                ruins.push(town.at + IVec2::new(town.radius + 12, rng.int(-8..=8)));
            }
        }
        Self { plan, ruins }
    }

    /// For `generate`, to put next to its tiles.
    fn ruins_in(&self, chunk: ChunkPos, grid: &ChunkGrid) -> Vec<IVec2> {
        self.ruins.iter().copied().filter(|ruin| grid.chunk_of(*ruin) == chunk).collect()
    }

    /// A town keeps its name, whatever else is drawn from the seed.
    fn town_name(&self, at: IVec2) -> Option<String> {
        let (_, town) = self.plan.town_at(at)?;
        let mut rng = SeededRng::for_coords(self.plan.seed(), town.at.x, town.at.y, NAMES);
        let start = rng.pick(&["Oak", "Mill", "Stone", "Winter"])?;
        let end = rng.pick(&["ford", "ham", "bridge"])?;
        Some(format!("{start}{end}"))
    }
}

let rules = WorldRules { biomes: vec![BiomeRules::new("forest")], ..WorldRules::default() };
let land = Land::new(WorldPlan::new(42, &rules)?);

let grid = ChunkGrid::new_2d(32, 16.0)?;
let ruin = land.ruins[0];
assert!(land.ruins_in(grid.chunk_of(ruin), &grid).contains(&ruin));

let town = land.plan.towns()[0];
let edge = town.at + IVec2::new(town.radius, 0);
assert!(land.town_name(edge).is_some());
assert_eq!(land.town_name(edge), land.town_name(town.at));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Tiles that the player changes

A chunk is made anew each time it is loaded. So keep what was changed in a resource, and change it
again when the chunk is back:

```rust
use std::collections::{BTreeMap, BTreeSet};

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_worldgen::ChunkPos;

#[derive(Component)]
struct Tiles(Vec<char>);

/// Which tiles of which chunk, by `ChunkGrid::index_of`. Save this with the game, as a list of
/// pairs: a `ChunkPos` can't be a key in JSON.
#[derive(Resource, Default)]
struct Dug(BTreeMap<ChunkPos, BTreeSet<usize>>);

/// Runs before the chunk is drawn.
fn dig_again(dug: Res<Dug>, mut arrived: Query<(&ChunkPos, &mut Tiles), Added<Tiles>>) {
    for (at, mut tiles) in &mut arrived {
        for &tile in dug.0.get(at).into_iter().flatten() {
            tiles.0[tile] = 'o';
        }
    }
}

let mut app = App::new();
app.init_resource::<Dug>().add_systems(Update, dig_again);
let at = ChunkPos::new(-1, 0);
app.world_mut().resource_mut::<Dug>().0.entry(at).or_default().insert(2);

let chunk = app.world_mut().spawn((at, Tiles(vec!['.'; 4]))).id(); // As the plugin does.
app.update();
assert_eq!(app.world().get::<Tiles>(chunk).unwrap().0, ['.', '.', 'o', '.']);
```

## Saving

- **The seed is enough** as long as the rules never change, or for a world that lasts one session. It
  is a single number, and gives the same plan again.
- **Save the `WorldPlan`** if players keep their world through updates of the game. New rules then
  make new worlds, and the old ones stay where they were. This needs the `serde` feature. A damaged
  plan is an error when it is read.
- **Neither holds the ground itself.** If `generate` changes, so does the ground under an old plan.
- **`WorldRules`** can be read from a file too. They are checked when a world is planned.
- **Chunks are never saved.** Save what the player changed, like `Dug` above.

## Without Bevy

```rust
use glam::IVec2;
use ouranos_worldgen::{BiomeRules, WorldPlan, WorldRules};

let rules = WorldRules {
    biomes: vec![BiomeRules::new("forest"), BiomeRules::new("desert")],
    ..WorldRules::default()
};
let plan = WorldPlan::new(42, &rules)?;
for road in plan.roads() {
    let (from, to) = (plan.towns()[road.from], plan.towns()[road.to]);
    assert_eq!((road.path.first(), road.path.last()), (Some(&from.at), Some(&to.at)));
}
assert_eq!(plan.biome_at(IVec2::new(-1, 0)), None);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Vectors come from `glam`, in the version that Bevy uses.

## Compatible Versions

| Bevy | `ouranos_worldgen` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
