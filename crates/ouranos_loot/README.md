# ouranos_loot

Weighted, nested loot tables. The game rolls a table, and keeps what dropped.

```rust
use ouranos_loot::{Loot, LootEntry, LootTable, LootTableError};
use ouranos_rng::SeededRng;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Gold,
    Potion,
    Sword,
    Crown,
}

// In a Bevy game: #[derive(Resource)]
struct LootTables {
    goblin: LootTable<Item>,
    chest: LootTable<Item>,
}

impl LootTables {
    fn new() -> Result<Self, LootTableError> {
        // One pick, by weight.
        let gear = LootTable::pick(
            1..=1,
            [(9.0, LootEntry::One(Item::Sword)), (1.0, LootEntry::One(Item::Crown))],
        )?;

        Ok(Self {
            // One to three picks, and half of them come up empty.
            goblin: LootTable::pick(
                1..=3,
                [
                    (50.0, LootEntry::Nothing),
                    (40.0, LootEntry::Many(Item::Gold, 1..=5)),
                    (10.0, LootEntry::One(Item::Potion)),
                ],
            )?,
            // Each with a chance of its own: gold always, a potion 30% of the time, gear 2%.
            chest: LootTable::chances([
                (1.0, LootEntry::Many(Item::Gold, 10..=50)),
                (0.3, LootEntry::One(Item::Potion)),
                (0.02, LootEntry::Table(gear)),
            ])?,
        })
    }
}

let tables = LootTables::new()?;
let mut rng = SeededRng::new(42, 7); // The seed of the world, and a salt for loot.

for Loot { item, quantity } in tables.chest.roll(&mut rng) {
    println!("{quantity} x {item:?}");
}
for Loot { item, quantity } in tables.goblin.roll(&mut rng) {
    println!("{quantity} x {item:?}");
}
# Ok::<(), LootTableError>(())
```

## Pieces

| Type | For |
|---|---|
| `LootTable` | What can drop, and how likely. |
| `LootEntry` | What one entry drops: `Nothing`, `One` item, `Many` of it, or what a nested `Table` drops. |
| `Loot` | What did drop: an item and its quantity. |

| A table made with | Drops |
|---|---|
| `pick(rolls, …)` | one entry per roll, each as likely as its share of the weights |
| `pick_distinct(rolls, …)` | the same, but no entry twice |
| `chances(…)` | every entry whose own chance comes up. A chance of 1 always does. |

To always drop gold and pick one thing besides, nest the pick in a `chances` table with a chance
of 1.

## Luck and level

`roll_with` changes the weights for one roll. It asks about each item, in nested tables too.

```rust
use ouranos_loot::{LootEntry, LootTable, LootTableError};
use ouranos_rng::SeededRng;

let gear = LootTable::pick(
    1..=1,
    [(9.0, LootEntry::One("sword")), (1.0, LootEntry::One("crown"))],
)?;
let mut rng = SeededRng::new(42, 7);
let (level, luck) = (3, 1.5);

let drops = gear.roll_with(&mut rng, |item, weight| match *item {
    "crown" if level < 10 => 0.0, // Not yet.
    "crown" => weight * luck,
    _ => weight,
});
assert_eq!(drops[0].item, "sword");
# Ok::<(), LootTableError>(())
```

- **Among picks** it is a weight: twice the weight is close to twice as likely for what is rare,
  and an item left out leaves its share to the others. `Nothing` keeps its weight.
- **Among chances** it is the chance itself: 0.02 becomes 0.03, and 1 or more is always.
- **A nested table follows what is in it.** If the crown has half of the weight in it, twice the
  weight for the crown makes the table one and a half times as likely. So luck does as much for a
  nested item as for any other. With nothing left in it, the table is never picked.
- **Two kinds of nested table stay as likely as they are** while anything is left in them: one with
  a chance of 1, because always is always, and a `chances` table, because its own chances already
  say how often its items drop.
- **A weight that is negative, infinite or not a number** counts as 0.

## Semantics

- **A table is checked when it is built,** and rolling it never fails. It is an error to have no
  entries or only zeros, a weight that is negative or not finite, a chance outside 0 to 1, or a range
  that is empty or only 0. The error says which entry, counted from 0.
- **`Nothing` can be picked again and again,** also by `pick_distinct`. That stops early when no
  other entry is left.
- **Entries are distinct, not items.** Two entries with the same item can both drop, as two `Loot`s.
- **A quantity of 0 is not a drop.** With `0..=2`, a third of the time there is none.
- **Drops come in order:** pick by pick, or entry by entry.
- **The same seed gives the same drops,** in every version of this crate.
- **A roll uses one number of the generator,** whatever drops. So a change to a table, or to the
  player's luck, never changes the rolls after it.

## Balancing

Roll the table a lot and count. It is right for every kind of table, nested or not, and for any luck:

```rust
use ouranos_loot::{LootEntry, LootTable, LootTableError};
use ouranos_rng::SeededRng;

let gear = LootTable::pick(
    1..=1,
    [(9.0, LootEntry::One("sword")), (1.0, LootEntry::One("crown"))],
)?;
let mut rng = SeededRng::new(0, 0);
let crowns = (0..10_000)
    .filter(|_| gear.roll(&mut rng).iter().any(|loot| loot.item == "crown"))
    .count();
assert!((900..1_100).contains(&crowns)); // About 1 in 10.
# Ok::<(), LootTableError>(())
```

## Files and saves

With the `serde` feature, a table can be read from a file, and is checked as it is read. The file
says the same as the code:

```rust
use ouranos_loot::LootTable;

let chest: LootTable<String> = serde_json::from_str(
    r#"{ "Chances": [
        [1.0, { "Many": ["gold", { "start": 10, "end": 50 }] }],
        [0.02, { "Table": { "Pick": [{ "start": 1, "end": 1 }, [
            [9, { "One": "sword" }],
            [1, { "One": "crown" }]
        ]] } }]
    ] }"#,
)?;
# Ok::<(), serde_json::Error>(())
```

`Loot` can be saved, for drops that still lie on the ground. Save the `SeededRng` too, or its rolls
start again from the first when the game is loaded.

## Compatible Versions

| Bevy | `ouranos_loot` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
