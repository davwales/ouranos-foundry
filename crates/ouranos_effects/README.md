# ouranos_effects

Timed effects that stack, tick and wear off: poison, haste, a shield, an aura. The crate keeps the
time and the stacks. What an effect does is up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_effects::{EffectDef, EffectDefs, EffectReportKind, EffectsPlugin, Stacking};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    Poison,
    Haste,
}

// Name the types once, and the rest of the game reads easily.
type Effects = ouranos_effects::Effects<Effect>;
type EffectsMut<'w, 's> = ouranos_effects::EffectsMut<'w, 's, Effect>;
type EffectMessage = ouranos_effects::EffectMessage<Effect>;

#[derive(Component)]
struct Life(f32);

fn setup(mut commands: Commands) {
    commands.spawn((Effects::default(), Life(100.0)));
}

fn drink_bad_potion(mut effects: EffectsMut, player: Single<Entity, With<Effects>>) {
    effects.apply(*player, Effect::Poison);
}

fn poison_hurts(mut messages: MessageReader<EffectMessage>, mut lives: Query<&mut Life>) {
    for EffectMessage { entity, report } in messages.read() {
        if report.kind == EffectReportKind::Ticked && report.id == Effect::Poison {
            if let Ok(mut life) = lives.get_mut(*entity) {
                life.0 -= 2.0 * report.stacks as f32;
            }
        }
    }
}

fn speed(effects: &Effects) -> f32 {
    if effects.has(&Effect::Haste) { 8.0 } else { 5.0 }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let defs = EffectDefs::new([
        (
            Effect::Poison,
            EffectDef::timed(8.0).tick_every(1.0).stacking(Stacking::AddStack).max_stacks(5),
        ),
        (Effect::Haste, EffectDef::timed(5.0)),
    ])?;

    App::new()
        .add_plugins(EffectsPlugin::<Effect>::new(defs))
        .add_systems(Startup, (setup, drink_bad_potion).chain())
        .add_systems(Update, poison_hurts);
    Ok(())
}
```

## Pieces

| Type | For |
|---|---|
| `EffectDef`, `EffectDefs` | The rules: how long an effect lasts, when it ticks, how it stacks. A resource. |
| `Effects` | The effects active on one entity. A component. |
| `EffectsMut` | Changes effects from any system, and announces it. A system parameter. |
| `EffectMessage` | What happened, to whom. |
| `EffectsPlugin` | Counts down in `FixedUpdate`, or in the schedule you name. |

- **Who caused it:** `EffectsMut<Effect, Entity>` lets you write
  `effects.apply(target, Apply::new(Effect::Poison).by(attacker))`, and every tick knows the
  attacker. Use an id of your own instead of `Entity` if you save the game.
- **For this one time:** `Apply::new(Effect::Stun).lasting(1.5 + rank)` and `.stacks(3)`.
- **Anything else:** `effects.change(target, |effects, defs| effects.add_stacks(defs, &Effect::Shield, -1))`.
- **An icon bar:** draw `effects.iter()`. Each has `stacks()`, `remaining()` and `fraction_left()`.

## Semantics

- **One of each id.** Applying an effect that is active does what its `Stacking` says:

  | `Stacking` | Applying it again |
  |---|---|
  | `Restart` (default) | starts its time again |
  | `AddStack` | adds a stack, up to `max_stacks`, and starts its time again |
  | `AddTime` | adds its time to what is left |
  | `Ignore` | changes nothing and reports nothing |

- **The latest to apply it is its source.**
- **Reports:** an effect is `Applied` once and then ends once, as `Expired` or `Removed`. In
  between it can be `Refreshed` (its stacks or time changed) and `Ticked`.
- **Ticks** come every `tick_every` from when it was first applied. Applying it again doesn't
  disturb them. A long step brings every tick it covers, but none past the end.
- **Order in one step:** effect by effect, in the order they were gained. For each: its ticks, then
  its end. A tick due exactly at the end comes first.
- **A reaction comes after the whole step.** The effect may be over by the time you read its tick.
  Removing it then does nothing, and applying it then is a new effect with its own ticks.
- **Taking the last stack ends it,** as `Removed`. Taking the last of its time, as `Expired`.
- **`Changed<Effects>`** is true when something is reported, not each time the clock moves.
- **An effect without rules** is never applied: `EffectsMut` logs an error, and
  `Effects::apply` returns `None`. One that is active when its rules are taken away ends, as
  `Removed`, on the next step.

## One effect that causes another

A system can't read `EffectMessage` and have `EffectsMut` side by side: Bevy stops the game as it
starts. A `ParamSet` lets them take turns.

```rust
use bevy_ecs::prelude::*;
use ouranos_effects::{EffectMessage, EffectReportKind, EffectsMut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    Haste,
    Exhaustion,
}

fn haste_wears_you_out(
    mut params: ParamSet<(MessageReader<EffectMessage<Effect>>, EffectsMut<Effect>)>,
) {
    let mut tired = Vec::new();
    for EffectMessage { entity, report } in params.p0().read() {
        if report.id == Effect::Haste && report.kind == EffectReportKind::Expired {
            tired.push(*entity);
        }
    }
    for entity in tired {
        params.p1().apply(entity, Effect::Exhaustion);
    }
}
```

## Turns instead of seconds

Add the plugin with `.manual()`. When a character's turn ends, one unit of time is one turn:
`effects.change(unit, |effects, defs| effects.advance(defs, 1.0))`.

## Definitions from a file

Add `EffectsPlugin::<Effect>::without_defs()`, and insert `EffectDefs` as a resource once the file
is loaded. Until then no effect moves on, not a loaded one either, and `EffectsMut` changes nothing
and logs an error. A system of the game that takes `Res<EffectDefs<Effect>>` needs
`.run_if(resource_exists::<EffectDefs<Effect>>)`.

To replace them while the game runs, insert them again. What is active keeps the time it has left,
and ticks at its new pace.

## Saving

With the `serde` feature, `Effects` saves its ids, stacks, sources, time left and tick phase, but
no rules. Loading reports nothing, so work out what an effect gives (a faster walk) from the
effects themselves, not from having seen `Applied`. `EffectDefs` can be read from a file, and is
checked as it is read.

## Without Bevy

```rust
use ouranos_effects::{EffectDef, EffectDefs, EffectReportKind, Effects};

let defs = EffectDefs::new([("burning", EffectDef::timed(2.0).tick_every(1.0))])?;
let mut effects = Effects::<&str>::default();
let applied = effects.apply(&defs, "burning");
assert!(applied.is_some());

let kinds: Vec<_> = effects.advance(&defs, 5.0).into_iter().map(|report| report.kind).collect();
assert_eq!(kinds, [EffectReportKind::Ticked, EffectReportKind::Ticked, EffectReportKind::Expired]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Extending

- **Immunity:** check before you apply. All sources of an effect going through one function of the
  game is the place for it.
- **Kinds of effect** (curse, magic): a method on your enum. A cleanse is
  `effects.change(player, |effects, _| { … })` removing the ids that match.
- **Stat modifiers:** see `ouranos_stats` and the `arena` demo.

## Compatible Versions

| Bevy | `ouranos_effects` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
