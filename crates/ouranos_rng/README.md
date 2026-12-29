# ouranos_rng

Random numbers that are the same for the same seed: on every machine, in every version of this
crate, and in the Godot version of Foundry before it. A saved seed keeps its world and its loot.

```rust
use ouranos_rng::{Draw, SeededRng};

// A salt gives each use of the seed its own numbers, so a new roll in one place
// doesn't change every roll after it somewhere else.
const TREASURE: u64 = 1;

let mut rng = SeededRng::new(42, TREASURE);
let damage = rng.int(1..=6);
assert_eq!(damage, 4); // This time and every time.
let speed = rng.between(0.9, 1.1);
let critical = rng.chance(0.05);
let door = rng.pick(&["left", "middle", "right"]);
let prize = rng.pick_weighted([70.0, 25.0, 5.0]); // Some(0), Some(1) or Some(2)
```

## Pieces

| Type | For |
|---|---|
| `SeededRng` | The generator. Small, cheap to copy around, and its state is one number. |
| `Draw` | What you ask of it. Works on any `rand` generator, not only `SeededRng`. |

- **`SeededRng::new(seed, salt)`** starts a stream. Name each salt with a constant.
- **`SeededRng::for_coords(seed, x, y, salt)`** starts the stream of one chunk or tile, whatever
  order they are visited in.
- **`derive()`** splits off a stream for nested work, at the cost of one number.
- **`serde`** (feature) saves a stream in the middle, so that loading doesn't re-roll what comes
  next.

## Semantics

- **The numbers never change.** `tests/csharp.rs` holds numbers recorded from the C# version. A
  change that breaks them breaks every saved seed.
- **Two seeds can give the same numbers.** For most salts, about 1 seed in 1,000 shares its numbers
  with another one, sometimes a neighbour. That is rare enough for the seed of a world. For many
  streams of which no two may be the same, such as one for each enemy, keep to one seed and use
  `for_coords(seed, number, 0, salt)`.
- **Only `Draw` promises that they never change.** `SeededRng` also works with the `rand` crate's own
  methods, but `rand` may change what those return in a minor version.
- **Nothing panics.** An empty range gives its start, and picking from nothing gives `None`.
  Neither uses up a number.
- **`chance` always uses one number,** even at 0 or 1, so changing a probability never shifts the
  rolls after it.
- **`pick_weighted` uses one number,** and treats a weight that is zero, negative, infinite or not
  a number as zero.
- **Not for secrets.** The next number can be worked out from the last.

## In a Bevy game

There is no resource to insert, because one shared stream would let every system disturb every
other. Give each use its own:

```rust,ignore
#[derive(Resource)]
struct LootRng(SeededRng);
```

## Compatible Versions

| Bevy | `ouranos_rng` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
