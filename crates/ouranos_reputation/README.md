# ouranos_reputation

Standing with regions, factions, towns and people, and how it spreads: help a farmer, and her town
thinks a little better of you too. What a standing leads to is up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_reputation::{ReputationPlugin, ScopeDef};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Vale,
    Oakham,
    Mira,
}

/// From the worst to the best, so that they compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Hostile,
    Neutral,
    Friendly,
}

// Name the types once, and the rest of the game reads easily.
type Reputation = ouranos_reputation::Reputation<Scope>;
type ReputationDefs = ouranos_reputation::ReputationDefs<Scope, Tier>;
type ReputationMut<'w, 's> = ouranos_reputation::ReputationMut<'w, 's, Scope, Tier>;
type ReputationMessage = ouranos_reputation::ReputationMessage<Scope, Tier>;

#[derive(Component)]
struct Player;

fn setup(mut commands: Commands) {
    commands.spawn((Player, Reputation::default()));
}

fn finish_quest(mut reputation: ReputationMut, player: Single<Entity, With<Player>>) {
    reputation.change(*player, Scope::Mira, 8.0);
}

fn price(player: Single<&Reputation, With<Player>>, defs: Res<ReputationDefs>) {
    let friends = player.tier(&defs, &Scope::Mira) >= Tier::Friendly;
    println!("that will be {}", if friends { 5 } else { 10 });
}

fn announce(mut messages: MessageReader<ReputationMessage>) {
    for ReputationMessage { report, .. } in messages.read() {
        if report.tier_after != report.tier_before {
            println!("{:?} is now {:?}", report.id, report.tier_after);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let defs = ouranos_reputation::ReputationDefs::new([
        (Scope::Vale, ScopeDef::top()),
        (Scope::Oakham, ScopeDef::under(Scope::Vale)),
        (Scope::Mira, ScopeDef::under(Scope::Oakham).factor(0.25)),
    ])?
    .with_tiers([(Tier::Hostile, -50.0), (Tier::Neutral, -5.0), (Tier::Friendly, 5.0)])?;

    App::new()
        .add_plugins(ReputationPlugin::new(defs))
        .add_systems(Startup, (setup, finish_quest).chain())
        .add_systems(Update, (price, announce));
    Ok(())
}
```

## Pieces

| Type | For |
|---|---|
| `ScopeDef`, `ReputationDefs` | The rules: what belongs to what, how much passes between them, and the tiers. A resource. |
| `Reputation` | What one character has done, and so its standings. A component. |
| `ReputationMut` | Changes standings from any system, and announces it. A system parameter. |
| `ReputationMessage` | Which standing moved, and whose. |
| `ReputationPlugin` | Adds the rules and the message. Nothing here passes with time, so it has no systems. |

- **A game without tiers** leaves out `with_tiers`, and the second type everywhere:
  `ReputationDefs<Scope>`, `ReputationMut<Scope>`.
- **Several players,** or villagers with opinions of each other: put a `Reputation` on each.
- **A list of standings:** go through `defs.iter()` and ask for the `standing` and `tier` of each.
- **Scopes made while the game runs,** such as a generated town:
  `defs.add(Scope::Town(7), ScopeDef::under(Scope::Vale))`, parents first. Do it in a system that
  doesn't take `ReputationMut`, which reads the rules.

## Semantics

- **A change counts fully at its own scope and partly along its line.** Each step up to a parent or
  down to a child multiplies it by the child's `factor`, which is 0.5 unless you say so. It never
  goes sideways: the neighbours only warm to you when you help the town itself.

  ```text
  vale ─ oakham ─ mira, tobin        a factor of 0.5 everywhere
       └ saltmere ─ ysolde
  ```

  | Change | vale | oakham | mira | tobin | saltmere | ysolde |
  |---|---|---|---|---|---|---|
  | mira +8 | 2 | 4 | 8 | 0 | 0 | 0 |
  | oakham +8 | 4 | 8 | 4 | 4 | 0 | 0 |
  | vale +8 | 8 | 4 | 2 | 2 | 4 | 2 |

- **A factor** of 0 cuts a scope off from its parent in both directions. 1 passes everything on.
- **A `base`** is where a standing starts. It carries down the same way, but not up: the people of a
  hostile town start out hostile.
- **A pinned scope stays put** whatever happens on its line: this one likes you regardless. Changes
  are still recorded, and `unpin` brings them out. What belongs to it doesn't notice the pin.
- **A tier** reaches from its lowest standing to the next tier's. The first one also covers
  everything below it.
- **Reports:** every scope whose standing moved is reported once, with its standing and tier before
  and after. A change behind a pin is not reported for the pinned scope.
- **Order in one change:** the scope itself, then its parents from near to far, then everything
  below it, each before its own children and otherwise in the order of their ids.
- **A scope without rules** has a standing of 0. `ReputationMut` logs an error instead of changing
  it, and `Reputation::change` reports nothing.
- **An amount that is not a finite number** changes nothing.
- **`Changed<Reputation>`** is true when a change or a pin is recorded, reported or not.
- **Rules that make no sense are an error:** an unknown parent, a scope that belongs to itself by
  way of its parents, an id that comes twice, a factor outside 0 to 1, tiers that don't rise.

## One change that causes another

Bevy doesn't let a system read `ReputationMessage` and take `ReputationMut` side by side. Put them
in a `ParamSet`, and collect what you read before you change anything. The answer is announced
after what it answers.

## Definitions from a file

Add `ReputationPlugin::<Scope, Tier>::without_defs()`, and insert `ReputationDefs` as a resource
once the file is loaded. Until then `ReputationMut` changes nothing and logs an error. A system of
the game that takes `Res<ReputationDefs<Scope, Tier>>` needs
`.run_if(resource_exists::<ReputationDefs<Scope, Tier>>)`.

To replace them while the game runs, insert them again. Every standing follows at once, and nothing
is reported.

## Saving

With the `serde` feature, `Reputation` saves the changes and the pins, but no standings and no
rules. New bases and factors therefore apply to old saves. Loading reports nothing, and neither
does adding a scope. What is saved for a scope without rules is kept, and counts once it has them,
so it doesn't matter whether you load first or add the generated towns first.

## Without Bevy

```rust
use ouranos_reputation::{Reputation, ReputationDefs, ScopeDef};

let defs = ReputationDefs::new([
    ("oakham", ScopeDef::top()),
    ("mira", ScopeDef::under("oakham")),
])?;
let mut reputation = Reputation::default();

let reports = reputation.change(&defs, "mira", 8.0);
assert_eq!((reports[1].id, reports[1].after), ("oakham", 4.0));
assert_eq!(reputation.standing(&defs, &"mira"), 8.0);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Extending

- **Names, icons and colours:** methods on your enums.
- **Why a standing changed:** the system that changes it knows, so say it there.
- **Rivals:** two calls. `change(player, Scope::Reds, 5.0)` and `change(player, Scope::Blues, -5.0)`.

## Compatible Versions

| Bevy | `ouranos_reputation` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
