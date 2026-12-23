# ouranos_saves

Save slots that survive crashes and updates. A save is swapped in whole or not at all, the one
before it is kept as a backup, and an older one can be brought up to date.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_saves::{SaveData, SaveError};
use serde::{Deserialize, Serialize};

/// What the load menu shows of a save.
#[derive(Serialize, Deserialize)]
struct Summary {
    place: String,
    hours: f64,
}

// Name the type once, and the rest of the game reads easily.
type SaveSlots = ouranos_saves::SaveSlots<Summary>;

/// Goes up when the shape of the saved data changes.
const VERSION: u32 = 1;

#[derive(Component, Serialize, Deserialize)]
struct Player {
    coins: u32,
    position: [f32; 2],
}

#[derive(Resource, Default)]
struct Notice(String);

fn save(
    player: Single<&Player>,
    mut data: ResMut<SaveData>,
    mut slots: ResMut<SaveSlots>,
) -> Result<&'static str, SaveError> {
    data.set("player", *player)?;
    let summary = Summary { place: "The cave".to_owned(), hours: 1.5 };
    slots.save("slot-1", &data, &summary)?;
    Ok("Saved")
}

fn load(
    mut commands: Commands,
    mut data: ResMut<SaveData>,
    slots: Res<SaveSlots>,
) -> Result<&'static str, SaveError> {
    let loaded = slots.load("slot-1")?;
    if let Some(player) = loaded.data.get::<Player>("player")? {
        commands.spawn(player);
    }
    *data = loaded.data;
    Ok(match loaded.header.from_backup {
        false => "Loaded",
        true => "Your last save was damaged. This is the one before it.",
    })
}

fn tell(In(outcome): In<Result<&'static str, SaveError>>, mut notice: ResMut<Notice>) {
    notice.0 = match outcome {
        Ok(done) => done.to_owned(),
        Err(problem) => format!("That didn't work: {problem}"),
    };
}

fn main() {
    let folder = std::env::temp_dir().join("my-game"); // A real game asks the system for one.
    App::new()
        .insert_resource(SaveSlots::new(folder, VERSION))
        .init_resource::<SaveData>()
        .init_resource::<Notice>()
        // A real game does these when a key or a button is pressed.
        .add_systems(Update, (save.pipe(tell), load.pipe(tell)));
}
```

## Pieces

| Type | For |
|---|---|
| `SaveData` | What is saved: values of the game's own types, each under a key. |
| `SaveSlots` | The slots in one folder: `save`, `load`, `delete`, `slots`, `header`. |
| `SaveHeader` | A save's version, time and metadata, without reading the rest. |
| `SaveError` | What went wrong. |

There is no plugin. The `bevy` feature makes `SaveData` and `SaveSlots` resources, and that is all.

- **The folder** is the game's choice. `data_local_dir()` of the `dirs` crate is the usual place, with
  the name of the game added. It is created with the first save.
- **A load menu** asks `slots.header(slot)` for each of `slots.slots()?`, or for each of its fixed
  slots. An `Err(SaveError::Empty(_))` is a free one.
- **A new game** starts with `data.clear()`.
- **Settings** don't belong here, or loading an old save would bring back the old volume. Bevy's
  own `bevy_settings` saves them.

## Levels, and what is spawned in them

Keep one `SaveData` for the whole game and set only the entries of what is there right now. Those
of other levels stay in it, and are saved along. So a level is remembered by setting its entry when
the player leaves it, and set up from that entry when they come back or load a save.

An `Entity` means nothing after loading. Give what is spawned an id of your own:

```rust
use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use ouranos_saves::{SaveData, SaveError};
use serde::{Deserialize, Serialize};

/// Comes from a counter that is saved too, so that no two enemies ever share one.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct EnemyId(u32);

#[derive(Component, Clone, Serialize, Deserialize)]
struct Enemy {
    life: f32,
    position: [f32; 2],
}

/// Before saving, and before leaving the cave.
fn remember_cave(
    enemies: Query<(&EnemyId, &Enemy)>,
    mut data: ResMut<SaveData>,
) -> Result<(), SaveError> {
    // Only the living are here, so a dead enemy drops out of the entry by itself.
    let living: BTreeMap<_, _> = enemies.iter().map(|(id, enemy)| (*id, enemy.clone())).collect();
    data.set("cave/enemies", &living)
}

/// After loading, and on entering the cave.
fn fill_cave(mut commands: Commands, data: Res<SaveData>) -> Result<(), SaveError> {
    let enemies = data.get::<BTreeMap<EnemyId, Enemy>>("cave/enemies")?;
    // `None` is a first visit. An empty map is a cave where all of them are dead.
    let first_visit = || BTreeMap::from([(EnemyId(1), Enemy { life: 30.0, position: [4.0, 0.0] })]);
    commands.spawn_batch(enemies.unwrap_or_else(first_visit));
    Ok(())
}
```

Something that moves between levels, such as a companion, gets an entry of its own. When it is gone
for good, `data.remove("companion")`.

## Saving in the background

`save` returns when the disk is done, and the player may see that as a hitch. For an autosave:

```rust
use bevy_ecs::prelude::*;
use ouranos_saves::{SaveData, SaveSlots};

fn autosave(data: Res<SaveData>, mut slots: ResMut<SaveSlots>) {
    slots.save_in_background("autosave", &data, &());
}

/// Every frame.
fn autosave_went_wrong(slots: Res<SaveSlots>) {
    for save in slots.finished() {
        if let Err(problem) = save.result {
            println!("{} was not saved: {problem}", save.slot); // Tell the player.
        }
    }
}
```

- **It saves the data as it is at that moment.** What changes after goes into the next save.
- **Saves are written in the order you asked for them.** Every other method waits for them first.
- **Quitting waits for them too,** when `SaveSlots` is dropped. Bevy does that on `AppExit`, but
  `std::process::exit` doesn't.
- **A failure is also logged,** because nobody asks for it once the game is quitting.

## Updates

When the shape of the saved data changes, raise the version and change older saves step by step
after loading them:

```rust
use ouranos_saves::{SaveData, SaveError};

const VERSION: u32 = 3;

fn update(data: &mut SaveData, from: u32) -> Result<(), SaveError> {
    if from < 2 {
        // Coins used to be a number with a fraction.
        let coins: f64 = data.get("coins")?.unwrap_or_default();
        data.set("coins", &(coins as u32))?;
    }
    if from < 3 {
        // The boat was taken out of the game.
        data.remove("boat");
    }
    Ok(())
}

// In the game: update(&mut loaded.data, loaded.header.version)?;
let mut data = SaveData::default();
data.set("coins", &7.5)?;
data.set("boat", &"red".to_owned())?;
update(&mut data, 1)?;
assert_eq!(data.get("coins")?, Some(7));
assert_eq!(data.keys().collect::<Vec<_>>(), ["coins"]);
# Ok::<(), SaveError>(())
```

- **A new field** needs no new version, only `#[serde(default)]`.
- **Without a type for the old shape,** read an entry as a `serde_json::Value` and change that.
- **A save from a newer version** is `SaveError::Newer`. The backup isn't tried, because nothing is
  damaged. Saving over it works, and makes it the backup.
- **Metadata** has no such step. If it can't be read any more it is `None`, and the save still loads.

## When something goes wrong

- **A crash or a power cut while saving** leaves the old save or the new one, never half of one. A
  new save is written beside the old, flushed to the disk, and then renamed over it.
- **A save that fails** leaves the slot as it was: on a full disk, for example.
- **A damaged save** is one that is cut short or isn't a save at all. The backup is loaded instead,
  and `from_backup` says so. A damaged save never becomes the backup. If neither can be read, it is
  `SaveError::Damaged`.
- **A header is only the first line,** so damage further down shows when the slot is loaded.
- **A changed digit is not noticed.** You can edit a save by hand, and so can the player.
- **Deleting a slot** deletes its backup too.
- **`saved_at` comes from the player's clock,** which can be wrong, or stand at 1970. Show it, but
  don't trust it to say which save is the newest.

## Semantics

- **`set` reads back what it wrote.** So a value that couldn't be loaded is an error now, while the
  last good save is still there, and the entry keeps its old value. These are errors:
  - NaN and infinity. For "no limit", use an `Option`.
  - A map whose keys are tuples, structs or enums with fields. Save a list of pairs. Numbers, strings
    and plain enums are fine as keys.
  - Values nested more than 127 deep.
- **Two things change without an error:** NaN or infinity right inside an `Option`, and `Some(None)`,
  come back as `None`.
- **Every other number comes back to the last bit,** `u128` too.
- **A slot name is an id,** not text for the player: `a-z`, `0-9`, `-` and `_`, at most 64, and none
  that Windows reserves, such as `con`. No capitals, because Windows takes `A` and `a` for the same
  file. What the player calls a save goes in the metadata.
- **One `SaveSlots` per folder.** Two don't wait for each other.
- **The web isn't supported.** It has no files.

## Files

`slot-1.save` and its backup `slot-1.save.bak` are two lines of JSON each: the header, then the data.
A file that ends in `.tmp` was left by a crash. The next save of that slot overwrites it.

```text
{"format":1,"version":1,"saved_at":1798022400,"metadata":{"place":"The cave","hours":1.5}}
{"player":{"coins":12,"position":[4.0,0.5]}}
```

## Without Bevy

```rust
use ouranos_saves::{SaveData, SaveSlots};

let folder = std::env::temp_dir().join(format!("my-game-{}", std::process::id()));
let mut slots = SaveSlots::<String>::new(&folder, 1);
let mut data = SaveData::default();
data.set("coins", &12)?;
slots.save("slot-1", &data, &"The cave".to_owned())?;

assert_eq!(slots.slots()?, ["slot-1"]);
assert_eq!(slots.header("slot-1")?.metadata.as_deref(), Some("The cave"));
assert_eq!(slots.load("slot-1")?.data.get("coins")?, Some(12));
std::fs::remove_dir_all(&folder)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Compatible Versions

| Bevy | `ouranos_saves` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
