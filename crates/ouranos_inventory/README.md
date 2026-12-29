# ouranos_inventory

Slots that hold stacks of items: a bag, a chest, a shop, what a hero wears. The crate keeps the
slots and the counts. What an item is and does is up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_inventory::{InventoryPlugin, ItemDef, ItemDefs};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Gold,
    Potion,
    Sword,
}

// Name the types once, and the rest of the game reads easily.
type Inventory = ouranos_inventory::Inventory<Item>;
type InventoryMut<'w, 's> = ouranos_inventory::InventoryMut<'w, 's, Item>;
type InventoryMessage = ouranos_inventory::InventoryMessage<Item>;

#[derive(Component)]
struct OnTheGround {
    item: Item,
    count: u32,
}

fn setup(mut commands: Commands) {
    commands.spawn(Inventory::new(20));
    commands.spawn(OnTheGround { item: Item::Potion, count: 3 });
}

fn pick_up(
    mut commands: Commands,
    mut inventories: InventoryMut,
    player: Single<Entity, With<Inventory>>,
    mut things: Query<(Entity, &mut OnTheGround)>,
) {
    for (entity, mut thing) in &mut things {
        // What doesn't fit stays where it is.
        thing.count = inventories.add(*player, thing.item, thing.count);
        if thing.count == 0 {
            commands.entity(entity).despawn();
        }
    }
}

fn tell(mut messages: MessageReader<InventoryMessage>) {
    for InventoryMessage { report, .. } in messages.read() {
        if report.after > report.before {
            println!("+{} {:?}", report.after - report.before, report.id);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let defs = ItemDefs::new([
        (Item::Gold, ItemDef::unlimited()),
        (Item::Potion, ItemDef::stacks_to(10)),
        (Item::Sword, ItemDef::single()),
    ])?;

    App::new()
        .add_plugins(InventoryPlugin::<Item>::new(defs))
        .add_systems(Startup, setup)
        .add_systems(Update, (pick_up, tell).chain());
    Ok(())
}
```

## Pieces

| Type | For |
|---|---|
| `ItemDef`, `ItemDefs` | The rules: how many of an item fit in one slot. A resource. |
| `Inventory` | The slots of one entity. A component. |
| `InventoryMut` | Changes inventories from any system, and announces it. A system parameter. |
| `InventoryMessage` | Which item came, went or changed slots, and whose it is. |
| `SlotRule` | What a slot accepts, if not everything. |

- **How many slots:** `Inventory::new(20)` has 20, always. `Inventory::growing()` has as many as it
  needs, for a wallet or a warehouse.
- **A price:** `if inventory.has(&Item::Gold, 50)`, and then `inventories.remove(player, &Item::Gold, 50)`.
- **Dragging a stack onto a slot,** of the same entity or another: `inventories.move_to((chest, 3),
  (player, 0), count)`. If that moved nothing, there is another item in the way, and
  `inventories.swap((chest, 3), (player, 0))` exchanges the two.
- **Using what is in a slot:** `inventories.take(player, slot, 1)`. `remove` would take the last one
  in the bag, not the one that was clicked.
- **Drawing it:** go through `inventory.slots()` when it has `Changed`. Each is a `Stack` or `None`.

## What a slot accepts

Equipment and weight are a rule of the game: a type that implements `SlotRule`. It says how many of an
item may lie in a slot, and 0 refuses the item. Every inventory in the game has the same type of rule,
so that items can go from one to the other, and a value of its own.

```rust
use ouranos_inventory::{Inventory, ItemDef, ItemDefs, ItemDefsError, SlotRule, Stack};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Helmet,
    Sword,
    Ore,
}

impl Item {
    fn weight(self) -> u32 {
        match self {
            Item::Helmet => 2,
            Item::Sword => 3,
            Item::Ore => 5,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Accepts {
    #[default]
    Anything,
    /// Slot 0 is for the head, and slot 1 for the hand.
    Equipment,
    UpToWeight(u32),
}

impl SlotRule<Item> for Accepts {
    fn most(&self, slot: usize, item: &Item, others: &[Option<Stack<Item>>]) -> u32 {
        match self {
            Accepts::Anything => u32::MAX,
            Accepts::Equipment => match (slot, item) {
                (0, Item::Helmet) | (1, Item::Sword) => 1,
                _ => 0,
            },
            Accepts::UpToWeight(limit) => {
                let carried: u32 =
                    others.iter().flatten().map(|stack| stack.count * stack.item.weight()).sum();
                limit.saturating_sub(carried) / item.weight()
            }
        }
    }
}

let defs = ItemDefs::new([
    (Item::Helmet, ItemDef::single()),
    (Item::Sword, ItemDef::single()),
    (Item::Ore, ItemDef::stacks_to(20)),
])?;

let mut worn = Inventory::<Item, Accepts>::new(2).with_rule(Accepts::Equipment);
assert_eq!(worn.add(&defs, Item::Sword, 1), 0);
assert_eq!(worn.get(1).map(|stack| stack.item), Some(Item::Sword));
assert_eq!(worn.add(&defs, Item::Ore, 1), 1);

let mut bag = Inventory::<Item, Accepts>::new(8).with_rule(Accepts::UpToWeight(32));
assert_eq!(bag.add(&defs, Item::Ore, 10), 4);
# Ok::<(), ItemDefsError<Item>>(())
```

- **What is worn is best an entity of its own,** such as a child of the player. As slots in the bag,
  `add` would fill them and `sort` would mix them up.
- **A limit that follows a stat:** call `set_rule` on the component when the stat has changed. What
  is too heavy by then stays. Until the bag is lighter, things only come out: the rule also refuses to
  let them change slots.

## Semantics

- **`add`** fills the stacks there are, then empty slots, each from the first slot to the last. It
  returns how many didn't fit.
- **`remove`** takes from the last slot to the first, up to the number asked for, and returns how many
  that were.
- **`move_to`** moves as many as fit and returns how many. The rest stays. It puts nothing onto
  another item.
- **`swap`** exchanges two slots, one of which may be empty. It is all or nothing: a slot that doesn't
  accept the whole stack leaves both as they were.
- **`split`** needs an empty slot that accepts the part, and leaves something of the stack.
- **`sort`** puts items in the order of their ids, in as few stacks as possible. If the rule would
  leave one of them without a slot, nothing changes.
- **An inventory that grows** has no empty slots at its end. The slot after the last one can be moved
  to, and is made then. An empty slot in the middle stays, so the others keep their numbers.
- **A report** says how many of an item there were and are, in all slots together. The two are equal
  when it only changed slots.
- **One change has one report for each item,** in the order of their ids. It compares before and
  after: what comes and goes again in one `change` is not reported.
- **Between two entities,** the one that `move_to` takes from is reported first.
- **A change that does nothing** has no message, and doesn't count for `Changed<Inventory>`.
- **An item without rules** never goes into a slot, and `add` logs an error. One that is there when
  its rules are taken away stays where it is until it is taken out.
- **A stack that is too large** after its rules have changed stays, and only gets smaller.
- **No more than `u32::MAX` of one item** fit in an inventory.
- **An entity may be gone** by the time you read its message. An entity without an inventory accepts
  nothing.

## Recipes

Several steps in one `change` are one change. This makes a sword of ore, or does nothing if the ore
or the room for it is missing:

```rust
use bevy_ecs::prelude::*;
use ouranos_inventory::InventoryMut;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Ore,
    Sword,
}

fn forge(inventories: &mut InventoryMut<Item>, smith: Entity) -> bool {
    let forged = inventories.change(smith, |inventory, defs| {
        let mut after = inventory.clone();
        let done = after.remove(&Item::Ore, 3) == 3 && after.add(defs, Item::Sword, 1) == 0;
        if done {
            *inventory = after;
        }
        done
    });
    forged.unwrap_or(false)
}

/// Whatever fits. The rest stays in the chest.
fn take_all(inventories: &mut InventoryMut<Item>, chest: Entity, player: Entity) {
    let stacks = inventories.get(chest).map(|chest| chest.slots().to_vec());
    for (slot, stack) in stacks.unwrap_or_default().into_iter().enumerate() {
        if let Some(stack) = stack {
            let left = inventories.add(player, stack.item, stack.count);
            inventories.take(chest, slot, stack.count - left);
        }
    }
}
```

A system can't read `InventoryMessage` and have `InventoryMut` side by side: Bevy stops the game as it
starts. A `ParamSet` lets them take turns.

```rust
use bevy_ecs::prelude::*;
use ouranos_inventory::{InventoryMessage, InventoryMut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Shard,
    Crystal,
}

fn four_shards_become_a_crystal(
    mut params: ParamSet<(MessageReader<InventoryMessage<Item>>, InventoryMut<Item>)>,
) {
    let mut complete = Vec::new();
    for InventoryMessage { entity, report } in params.p0().read() {
        if report.id == Item::Shard && report.after >= 4 {
            complete.push(*entity);
        }
    }
    for entity in complete {
        // Two messages may tell of the same four, and a full bag may have no room for the crystal.
        params.p1().change(entity, |inventory, defs| {
            let mut after = inventory.clone();
            if after.remove(&Item::Shard, 4) == 4 && after.add(defs, Item::Crystal, 1) == 0 {
                *inventory = after;
            }
        });
    }
}
```

## Definitions from a file

Add `InventoryPlugin::<Item>::without_defs()`, and insert `ItemDefs` as a resource once the file is
loaded. Until then `InventoryMut` changes nothing and logs an error. A system of the game that takes
`Res<ItemDefs<Item>>` needs `.run_if(resource_exists::<ItemDefs<Item>>)`.

To replace them while the game runs, insert them again. What is in a slot stays there, also when it
wouldn't fit any more.

## Saving

With the `serde` feature, `Inventory` saves its slots with their ids and counts, but no rules, neither
those of the items nor its own: call `with_rule` on what you load. Loading reports nothing. `ItemDefs`
can be read from a file, and is checked as it is read: `{ "Potion": { "stack": 10 }, "Sword": {} }`. A
`stack` of `null` is no limit, and an item without one doesn't stack.

A loaded inventory has as many slots as when it was saved. If an update made the bag larger, add what
was loaded to a new one.

## Without Bevy

```rust
use ouranos_inventory::{Inventory, InventoryReport, ItemDef, ItemDefs};

let defs = ItemDefs::new([("potion", ItemDef::stacks_to(10))])?;
let mut bag = Inventory::<&str>::new(2);

let before = bag.clone();
assert_eq!(bag.add(&defs, "potion", 25), 5);
assert_eq!(bag.count(&"potion"), 20);
assert_eq!(bag.reports_since(&before), [InventoryReport { id: "potion", before: 0, after: 20 }]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Extending

- **An item that isn't like the others of its kind,** such as a sword with 12 of 50 durability: make
  that part of the id, `Item::Sword { wear: 12 }`, if it has few values, and give rules to each. If
  it has many, let the id name an entry in a table of your own, `Item::Unique(7)`.
- **Would it fit?** `inventory.clone().add(&defs, item, count) == 0`.
- **Loot:** hand each `Loot` that `ouranos_loot` rolls to `add`, as the `inventory` demo does.
- **Stats from what is worn:** read the inventory when it has `Changed`, and set the modifiers of each
  slot. See `ouranos_stats`.

## Compatible Versions

| Bevy | `ouranos_inventory` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
