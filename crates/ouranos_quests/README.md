# ouranos_quests

Quests and achievements that move on as things happen: defeat three wolves, hold 100 gold, talk to
the elder. The crate keeps what is done and tells you when it is enough. Titles, rewards and the
quest log are up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_quests::{QuestDef, QuestReportKind, QuestsPlugin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Quest {
    Wolves,
    Savings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Goal {
    DefeatWolf,
    HoldGold,
    TalkTo(Npc),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Npc {
    Elder,
}

// Name the types once, and the rest of the game reads easily.
type Quests = ouranos_quests::Quests<Quest, Goal>;
type QuestDefs = ouranos_quests::QuestDefs<Quest, Goal>;
type QuestsMut<'w, 's> = ouranos_quests::QuestsMut<'w, 's, Quest, Goal>;
type QuestMessage = ouranos_quests::QuestMessage<Quest, Goal>;

#[derive(Message)]
enum Deed {
    DefeatedWolf,
    Talked(Npc),
}

#[derive(Component)]
struct Wallet(f32);

fn setup(mut commands: Commands) {
    commands.spawn((Quests::default(), Wallet(20.0)));
}

fn first_quest(mut quests: QuestsMut, player: Single<Entity, With<Quests>>) {
    quests.start(*player, Quest::Wolves);
}

// What happened in the game becomes a goal here, and nowhere else.
fn progress(
    mut deeds: MessageReader<Deed>,
    mut quests: QuestsMut,
    player: Single<(Entity, &Wallet)>,
) {
    let (player, wallet) = *player;
    for deed in deeds.read() {
        let goal = match deed {
            Deed::DefeatedWolf => Goal::DefeatWolf,
            Deed::Talked(npc) => Goal::TalkTo(*npc),
        };
        quests.count(player, &goal, 1.0);
    }
    // Fine to call every frame. It reports something only when the value has risen.
    quests.reach(player, &Goal::HoldGold, wallet.0);
}

fn reward(mut messages: MessageReader<QuestMessage>, mut wallets: Query<&mut Wallet>) {
    for QuestMessage { entity, report } in messages.read() {
        if report.kind == QuestReportKind::Completed {
            if let Ok(mut wallet) = wallets.get_mut(*entity) {
                wallet.0 += 50.0;
            }
        }
    }
}

// A system can't read and write the same messages at once. A `ParamSet` takes turns.
fn next_quest(mut params: ParamSet<(MessageReader<QuestMessage>, QuestsMut)>) {
    let finished: Vec<(Entity, Quest)> = params
        .p0()
        .read()
        .filter(|message| message.report.kind == QuestReportKind::Completed)
        .map(|message| (message.entity, message.report.id))
        .collect();
    for (player, quest) in finished {
        if quest == Quest::Wolves {
            params.p1().start(player, Quest::Savings);
        }
    }
}

fn log_text(quests: &Quests, defs: &QuestDefs) -> String {
    let mut text = String::new();
    for quest in quests.active() {
        text += &format!("{quest:?}\n");
        for (goal, progress) in quests.progress(defs, quest) {
            text += &format!("  {goal:?} {}/{}\n", progress.value, progress.target);
        }
    }
    text
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let defs = QuestDefs::new([
        (
            Quest::Wolves,
            QuestDef::new([(Goal::DefeatWolf, 3.0), (Goal::TalkTo(Npc::Elder), 1.0)]),
        ),
        (Quest::Savings, QuestDef::new([(Goal::HoldGold, 100.0)])),
    ])?;

    App::new()
        .add_plugins(QuestsPlugin::new(defs))
        .add_message::<Deed>()
        .add_systems(Startup, (setup, first_quest).chain())
        .add_systems(Update, (progress, reward, next_quest).chain());
    Ok(())
}
```

## Pieces

| Type | For |
|---|---|
| `QuestDef`, `QuestDefs` | The goals of each quest, and how much of each is enough. A resource. |
| `Quests` | The active, completed and failed quests of whoever has them. A component. |
| `QuestsMut` | Changes quests from any system, and announces it. A system parameter. |
| `QuestMessage` | What happened, to whom. |
| `QuestsPlugin` | Adds the definitions and the messages, and puts loaded quests right. |

- **A quest log:** `active()`, `completed()`, `failed()`, and `progress(defs, quest)` for a line per
  goal. Draw it again when `Changed<Quests>` says so.
- **A counter beside the wolves:** `progress_of(defs, quest, goal)`.
- **A toast** ("Wolves 2/3"): `QuestReportKind::Progressed` has the goal, its value and its target.
- **Anything else:** `quests.change(player, |quests, defs| quests.start_all(defs))`.

## Semantics

- **A goal is one thing to do,** and any number of quests can have it. `count` and `reach` move it
  in every active quest that does.
- **`count` adds, `reach` raises to a value.** The goal itself doesn't know which one you use.
- **Progress only rises,** and stops at the target. Less gold later takes nothing back. An amount of
  0 or less changes nothing, and neither does a goal that is done.
- **A quest knows nothing from before it started.** Call `reach` every frame, or when the quest
  starts, and it catches up on what is held already.
- **Goals are done in any order.** The last one completes the quest.
- **Order in one call:** quest by quest, in the order they were started. For each: `Progressed`,
  then `GoalDone`, then `Completed`.
- **A completed quest stays completed, and a failed one stays failed.** Neither can be started again,
  unless you `forget` it: then it can, from zero.
- **An abandoned quest is forgotten.** It can be started again, from zero.
- **Only the game knows when a quest is lost,** so only `fail` does that. The progress of a failed
  quest is not kept.
- **A reaction comes after the whole call.** A quest that starts when another completes gets nothing
  of what completed it.
- **`Changed<Quests>`** is true when something is reported.
- **A quest without a definition** is never started: `QuestsMut` logs an error, and `Quests::start`
  returns `None`. A quest without goals is an error in `QuestDefs::new`.

## Achievements

An achievement is a quest that everyone is on from the start. Give them an id type of their own, and
start them all:

```rust
use ouranos_quests::{QuestDef, QuestDefs, Quests};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Achievement {
    Hunter,
    StoryTold,
}

let defs = QuestDefs::new([
    (Achievement::Hunter, QuestDef::new([("defeat wolf", 100.0)])),
    (Achievement::StoryTold, QuestDef::new([("finish story", 1.0)])),
])?;

let mut achievements = Quests::default(); // Or what was saved.
let _ = achievements.start_all(&defs);

let _ = achievements.count(&defs, &"defeat wolf", 100.0);
assert!(achievements.is_completed(&Achievement::Hunter));

// By hand, whatever its progress:
let _ = achievements.complete(&Achievement::StoryTold);
assert!(achievements.is_completed(&Achievement::StoryTold));
# Ok::<(), Box<dyn std::error::Error>>(())
```

This is also how to use the crate without Bevy. With it, add a second plugin,
`QuestsPlugin::<Achievement, Goal>::new(defs)`, spawn the player with both components, and report
every deed to both. The `quests` demo does.

- **Call `start_all` on a loaded one too.** It starts the achievements added since, and leaves the
  others as they are.
- **Progress towards a locked one** is `progress(defs, id)`, as in a quest log.

## Definitions from a file

Add `QuestsPlugin::<Quest, Goal>::without_defs()`, and insert `QuestDefs` as a resource once the
file is loaded. Until then every quest stays as it was loaded, and `QuestsMut` changes nothing and
logs an error. A system of the game that takes `Res<QuestDefs<Quest, Goal>>` needs
`.run_if(resource_exists::<QuestDefs<Quest, Goal>>)`.

To replace them while the game runs, insert them again. The next `FixedUpdate` puts the active
quests right, as it does after loading.

## Saving

With the `serde` feature, `Quests` saves ids and progress, but no targets. `QuestDefs` can be read
from a file, and is checked as it is read.

Loading reports nothing. When the definitions have changed since the save, the plugin puts it right
in the next `FixedUpdate`, in `QuestsSystems`. Without Bevy, call `settle` after loading.

| Since the save | What happens |
|---|---|
| A target was lowered, or a goal taken out | What is met now counts as done. If that is all of the quest, it is `Completed` on the next step. |
| A target was raised, or a goal added | It has to be met. The goal keeps its progress, and a new one starts at 0. |
| The quest is no longer defined | It is `Abandoned` on the next step. |
| Any of these, for a completed or failed quest | Nothing. It stays completed or failed. |

To take a quest or a goal out of the game, take it out of the definitions and leave its id in your
enum. A save with an id that the enum doesn't have can't be read.

## Extending

- **Title, reward, who gives it, what comes next:** a method on your enum, with a `match`.
- **A time limit:** count the time down yourself, for as long as the quest `is_active`, and then call
  `fail`.
- **A bounty for every day:** when a new day starts, `forget` yesterday's and `start` it again.
- **Any enemy, or a wolf:** two goals. A wolf counts for `DefeatAny` and for `DefeatWolf`.
- **A quest for the whole party:** put `Quests` on an entity of its own, and report everyone's deeds
  to it.

## Compatible Versions

| Bevy | `ouranos_quests` | Branch |
|---|---|---|
| 0.20 | 0.2 | `bevy-0.20` |
