# ouranos_stats

Numbers with modifiers: strength, max health, speed, and the gear, effects and talents that change
them. The crate works out what a stat is worth. What it is good for is up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_stats::{Modifier, StatDef, StatsPlugin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stat {
    MaxHealth,
    Speed,
}

/// Everything that can give modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Shield,
    Sword,
}

// Name the types once, and the rest of the game reads easily.
type StatDefs = ouranos_stats::StatDefs<Stat>;
type Stats = ouranos_stats::Stats<Stat, Source>;
type StatsMut<'w, 's> = ouranos_stats::StatsMut<'w, 's, Stat, Source>;

#[derive(Component)]
struct Health {
    now: f32,
    max: f32,
}

fn setup(mut commands: Commands) {
    commands.spawn((Stats::default(), Health { now: 100.0, max: 100.0 }));
    // This one is slower than the others.
    commands.spawn(Stats::new([(Stat::Speed, 3.0)]));
}

fn raise_shield(mut stats: StatsMut, player: Single<Entity, With<Health>>) {
    let shield = [Modifier::add(Stat::MaxHealth, 50.0), Modifier::percent(Stat::Speed, -0.1)];
    stats.set_modifiers(*player, Source::Shield, shield);
}

/// A swap is one change, so nobody sees the player without either.
fn draw_large_sword(mut stats: StatsMut, player: Single<Entity, With<Health>>) {
    stats.change(*player, |stats, _| {
        stats.remove_modifiers(&Source::Shield);
        stats.set_modifiers(Source::Sword, [Modifier::multiply(Stat::Speed, 0.8)]);
    });
}

fn walk(defs: Res<StatDefs>, walkers: Query<&Stats>) {
    for stats in &walkers {
        let speed = stats.value(&defs, &Stat::Speed);
        // …
    }
}

/// Runs after everything that changes stats.
fn follow_max_health(
    defs: Res<StatDefs>,
    mut changed: Query<(&Stats, &mut Health), Changed<Stats>>,
) {
    for (stats, mut health) in &mut changed {
        health.max = stats.value(&defs, &Stat::MaxHealth);
        health.now = health.now.min(health.max);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let defs = StatDefs::new([
        (Stat::MaxHealth, StatDef::new(100.0).min(1.0)),
        (Stat::Speed, StatDef::new(5.0).min(0.0).max(12.0)),
    ])?;

    App::new()
        .add_plugins(StatsPlugin::new(defs))
        .add_systems(Startup, (setup, raise_shield, draw_large_sword).chain())
        .add_systems(Update, (walk, follow_max_health));
    Ok(())
}
```

## Pieces

| Type | For |
|---|---|
| `StatDef`, `StatDefs` | Where each stat starts, and its limits. A resource. |
| `Modifier`, `Change` | A stat, and what to do to it. Plain data that the definition of an item can hold. |
| `Stats` | The bases one entity has of its own, and its modifiers. A component. |
| `StatsMut` | Changes stats from any system, and announces it. A system parameter. |
| `StatMessage` | Which stat moved, whose, from what value to what value. |
| `StatsPlugin` | The resource and the message. There are no systems: nothing happens by itself. |

- **A level-up:** `stats.set_base(player, Stat::Speed, 6.0)`.
- **Gear comes off:** `stats.remove_modifiers(player, &Source::Shield)`.
- **A tooltip:** `stats.modifiers(&Stat::Speed)` lists who gives what.
- **A swap:** if one source replaces another, use `change` as above. If the slot is the source,
  `set_modifiers` with those of the new item is enough.

## Following a stat

React to `Changed<Stats>` and read the value, as `follow_max_health` does. It runs once after all
changes, however many there were, and also for an entity that was just spawned or loaded.

Don't set max health from each `StatMessage`. If a -50 helmet comes off and a +50 one goes on in two
changes, max health moves twice, and on the way it may cost the player health. Messages are for what
is shown each time: a sound, or "+5 strength" above a head.

## Semantics

- **The value** is `(base + adds) × (1 + percents) × factors`, then held within the limits. With a
  base of 10, +5, +20%, +30% and ×2: (10 + 5) × 1.5 × 2 = 45.

  | Modifier | Its number | Two of them |
  |---|---|---|
  | `Modifier::add` | an amount | add up |
  | `Modifier::percent` | a part: 0.2 is +20% | add up |
  | `Modifier::multiply` | a factor: 1.5 is ×1.5 | multiply |
  | `Modifier::override_to` | the value itself, and a priority | the higher priority wins, or else the latest |

- **An override** replaces the result, whatever the other modifiers say.
- **The order of modifiers makes no difference,** except between two overrides of the same priority.
- **A base has no limits,** so removing a large penalty brings back the real value.
- **A source gives what it was last set to,** so setting it twice doesn't count twice.
- **A source is who gives it, not what it is.** Two equal rings count twice only if their sources
  differ: use the slot, or the item's own id or `Entity`.
- **A value is worked out when it is read,** so it is never out of date, even after a definition
  changed. Nobody is told of that.
- **A change is reported** when the final value moved: each stat once, with the difference, in the
  order of their ids. What happens inside one `change` doesn't count.
- **`Changed<Stats>`** is true when a base or a modifier is different, even if no value moved.
- **A message can outlive its entity.** `StatsMut` does nothing to one that is gone.
- **A system can't read `StatMessage` and have `StatsMut`** side by side. Put them in a `ParamSet`.
- **A stat without a definition** starts at 0 and has no limits.
- **A number that isn't finite** is left out, and `StatsMut` logs an error. A value is always finite.

## Definitions from a file

Add `StatsPlugin::<Stat>::without_defs()`, and insert `StatDefs` as a resource once the file is
loaded. Until then `StatsMut` changes nothing and logs an error, and its `value` is `None`. A system
of the game that takes `Res<StatDefs<Stat>>` needs `.run_if(resource_exists::<StatDefs<Stat>>)`.

To replace them while the game runs, insert them again. Every value follows at once, but nobody is
told: work out again what follows a stat.

## Saving

With the `serde` feature, `Stats` saves the bases an entity has of its own, and nothing else. A stat
that never got one follows its definition, also when an update changes that.

**Modifiers are not saved.** Gear, effects and talents are saved as what they are, and give their
modifiers again when they are loaded. Give them to the loaded `Stats` before you spawn it, or max
health is without them for a moment.

`StatDefs` and `Modifier` can be read from a file, and `StatDefs` is checked as it is read.

## Without Bevy

```rust
use ouranos_stats::{Modifier, StatDef, StatDefs, Stats};

let defs = StatDefs::new([("strength", StatDef::new(10.0))])?;
let mut stats = Stats::<&str, &str>::default();
let reports = stats.change(&defs, |stats| {
    stats.set_modifiers("sword", [Modifier::add("strength", 5.0)]);
    stats.set_modifiers("rage", [Modifier::multiply("strength", 2.0)]);
});

assert_eq!(reports.len(), 1);
assert_eq!((reports[0].before, reports[0].after), (10.0, 30.0));
assert_eq!(stats.value(&defs, &"strength"), 30.0);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Only `change` reports. Call `set_base` and `set_modifiers` without it to prepare stats that nobody
follows yet.

## Extending

- **An effect that changes stats:** give the effect a source. When it starts, or its stacks change,
  set its modifiers, once for each stack. When it ends, remove them.
- **A stat that depends on another:** a function of the game, such as
  `fn max_health(stats, defs) -> f32` that adds ten times the vitality.
- **A formula of your own,** such as diminishing returns: the same, around `value`.
- **Immunity:** check before you set the modifiers.

## Compatible Versions

| Bevy | `ouranos_stats` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
