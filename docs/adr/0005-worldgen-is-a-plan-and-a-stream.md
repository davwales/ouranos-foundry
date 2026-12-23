# ADR 0005: World generation is a plan and a stream of chunks

**Status:** accepted

## Context

The Godot version had two pipelines of passes, set up as nodes with a configuration of their own.
A chunk was a square of whole numbers. A pass that a game added had nowhere to put its data (#97),
tile numbers overlapped, starting a new world took three calls (#98), and only one 2D player could
load chunks (#96). Half of its 4,000 lines configured, ordered and checked passes. No game uses it
yet, so nothing has to stay as it was.

## Considered options

- **Port the pipelines:** a pass would be a trait object in a list, and a chunk a bag of layers.
  The game would still work around both.
- **Only the streaming:** every game would write its own regions, towns and roads.
- **A plan and a stream, joined by one function of the game:** the crate has the two parts that are
  hard to get right, and the game has the part that makes it that game.

## Decision

The third. `ouranos_worldgen` has two halves that don't know each other:

- **`WorldPlan`** is plain Rust. From a seed and rules it places regions, each with a biome, towns
  that keep their distance, and roads that connect them all. It answers what is at a tile:
  `biome_at`, `town_at`, `road_at`.
- **Chunks** are streamed by the plugin. The game implements one trait: `generate(&self, at, grid)`
  returns its own chunk component, or several, built on a background thread. Entities with a
  `ChunkLoader` say where chunks are wanted, in 2D or on the ground of a 3D world.

What used to be a pass is a function that `generate` calls, in the order it is written.

- **No sines, no float distances in the plan.** They differ between platforms, and two players with
  the same seed must get the same world.
- **The world is a resource.** Inserting one starts it, inserting another replaces every chunk, and
  removing it clears them. That is the whole new-game flow.
- **A place to keep loaded** is an entity with a `ChunkLoader`, like the player.
- **It runs in `PreUpdate`,** not in `FixedUpdate` like the other plugins. How long a chunk takes has
  nothing to do with the game's time, which may well be paused behind a loading screen.

## Consequences

- Names, points of interest, tile numbers and custom layers are the game's. The README shows ruins
  near towns as the example.
- Tiles that players change are the game's to keep, since only it knows what a tile is. The README
  and the demo show how, in a few lines.
- A game without regions and towns, such as one of endless noise, uses the stream alone.
- A seed gives another world than it did in the Godot version.
