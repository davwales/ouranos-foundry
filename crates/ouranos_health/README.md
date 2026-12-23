# ouranos_health

Damage, healing, death and revival, for the player, a monster or a barrel. The crate keeps the
number and says what happened to it. Armour, bars and what dying means are up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_health::{Health, HealthMessage, HealthMut, HealthPlugin, HealthReport};

#[derive(Component)]
struct Goblin;

fn setup(mut commands: Commands) {
    commands.spawn((Goblin, Health::new(30.0)));
}

fn fireball(mut health: HealthMut, goblins: Query<Entity, With<Goblin>>) {
    for goblin in &goblins {
        health.damage(goblin, 12.0);
    }
}

fn bury(mut commands: Commands, mut messages: MessageReader<HealthMessage>) {
    for message in messages.read() {
        if message.report == HealthReport::Died {
            commands.entity(message.entity).try_despawn();
        }
    }
}

App::new()
    .add_plugins(HealthPlugin::new())
    .add_systems(Startup, setup)
    .add_systems(Update, (fireball, bury).chain());
```

## Pieces

| Type | For |
|---|---|
| `Health` | `current()`, `max()`, `fraction()`, `is_dead()`. A component. |
| `HealthMut` | Changes health from any system, and announces it. A system parameter. |
| `HealthMessage` | What happened, to whom, and the health after it. |
| `HealthReport` | `Damaged(amount)`, `Healed(amount)`, `MaxChanged`, `Died` or `Revived`. |
| `HealthPlugin` | Makes the messages work. It runs nothing by itself. |

- **Hurt and heal:** `damage`, `heal`, `kill`, `revive`.
- **Decide it yourself:** `set`, `reset_to_full`, `set_max`, `set_invulnerable`.
- **A bar:** draw `health.fraction()` from the component, or from `message.health`.
- **Anything else:** `health.change(target, |health| …)` does several things as one change, and
  returns what your closure does.
- **To look something up** in a system that has `HealthMut`, use `health.get(entity)`. Bevy
  refuses a second query for `Health` there.

## Who did it

Make one type for all you want to know about a hit, and name it once. The rest of the game reads
as before.

```rust
use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_health::{HealthPlugin, HealthReport};

#[derive(Clone)]
struct Hit {
    attacker: Entity,
    fire: bool,
}

type HealthMut<'w, 's> = ouranos_health::HealthMut<'w, 's, Hit>;
type HealthMessage = ouranos_health::HealthMessage<Hit>;

fn burn(attacker: Entity, target: Entity, health: &mut HealthMut) {
    health.by(Hit { attacker, fire: true }).damage(target, 12.0);
}

fn reward(mut messages: MessageReader<HealthMessage>) {
    for message in messages.read() {
        if message.report == HealthReport::Died && let Some(hit) = &message.source {
            println!("{} gets a point", hit.attacker);
        }
    }
}

App::new()
    .add_plugins(HealthPlugin::<Hit>::default())
    .add_systems(Update, reward);
```

`by` works for `damage`, `heal`, `kill`, `revive` and `change`. Without it, `source` is `None`.

## Semantics

- **Dead is 0 health.** It is never stored apart from that.
- **`damage` returns what really came off:** 10 if only 10 was left. 0 means that the hit did
  nothing: the target is dead, invulnerable or gone, or armour took it all. `heal` returns what was
  gained.
- **`kill`** ignores invulnerability.
- **Healing the dead does nothing.** `revive` brings them back, and does nothing to the living.
- **`set` and `reset_to_full`** work on anyone: alive, dead or invulnerable. They are reported as
  the damage, healing, death or revival they come to.
- **`set_max` leaves the current health alone,** unless it is more than the new maximum. What is
  cut off then is not `Damaged`: the report is `MaxChanged`. The maximum is at least 1, so changing
  it never kills.
- **One change reports** `Damaged`, `Healed` or `MaxChanged`, and then `Died` or `Revived`. It
  compares before and after, so hurting and healing in one `change` report only the difference.
- **A death is reported once,** by the change that caused it.
- **A change that does nothing** has no message, and doesn't count for `Changed<Health>`. Turning
  invulnerability on or off counts, but has no message.
- **Odd numbers do no harm.** A negative amount is 0, an infinite one is all there is, and NaN is
  ignored.
- **Amounts are `f32`,** so 12.3 off 100 may come back as 12.300003. Round what you show.
- **An entity may be gone** by the time you read its message.

## Damage that causes damage

For thorns, or a link between two monsters, a system reads `HealthMessage` and then changes health.
Bevy doesn't let it have both side by side, and stops the game as it starts. A `ParamSet` lets them
take turns.

```rust
use bevy_ecs::prelude::*;
use ouranos_health::{HealthMessage, HealthMut, HealthReport};

#[derive(Component)]
struct LinkedTo(Entity);

fn share_pain(
    mut params: ParamSet<(MessageReader<HealthMessage>, HealthMut)>,
    links: Query<&LinkedTo>,
) {
    let mut shared = Vec::new();
    for message in params.p0().read() {
        if let (HealthReport::Damaged(amount), Ok(link)) = (message.report, links.get(message.entity)) {
            shared.push((link.0, amount / 2.0));
        }
    }
    for (other, amount) in shared {
        params.p1().damage(other, amount);
    }
}
```

What is announced in answer is read on the next run. Two monsters linked to each other pass the
pain back and forth, less each time, unless you stop it.

## A maximum that follows something else

Work out the maximum in one place, after everything that changes it, and set it once per step.
Then swapping one ring of +50 for another costs no health, because the maximum never dips.

```rust
use bevy_ecs::prelude::*;
use ouranos_health::{Health, HealthMut};

#[derive(Component)]
struct Rings(Vec<f32>);

impl Rings {
    fn max_health(&self) -> f32 {
        100.0 + self.0.iter().sum::<f32>()
    }
}

fn spawn(mut commands: Commands) {
    let rings = Rings(vec![50.0]);
    commands.spawn((Health::new(rings.max_health()), rings));
}

// Runs after the systems that change rings.
fn follow_rings(mut health: HealthMut, wearers: Query<(Entity, &Rings), Changed<Rings>>) {
    for (entity, rings) in &wearers {
        health.set_max(entity, rings.max_health());
    }
}
```

A higher maximum doesn't heal. Gaining a level usually does:
`health.change(player, |health| { health.set_max(120.0); health.reset_to_full() })`.

## Saving

With the `serde` feature, `Health` saves its current health and its maximum, but not whether it is
invulnerable. What it loads is brought within bounds. Loading reports nothing, so a game that
saves the dead looks for `is_dead()` after it.

## Without Bevy

```rust
use ouranos_health::{Health, HealthReport};

let mut hero = Health::new(100.0);
let before = hero.clone();
assert_eq!(hero.damage(130.0), 100.0);
assert!(hero.is_dead());

let reports: Vec<_> = hero.reports_since(&before).collect();
assert_eq!(reports, [HealthReport::Damaged(100.0), HealthReport::Died]);
```

## Extending

- **Armour, resistances, a shield:** one function of the game works out the damage and then calls
  `damage`. What should ignore armour calls `damage` itself.
- **Surviving a lethal hit:**
  `health.change(target, |health| health.damage(amount.min(health.current() - 1.0)))`.
- **A spell paid with health:** `let paid = health.damage(caster, 20.0);`. Don't cast it when
  `paid` is 0, and give back a share with `heal`.
- **Invulnerable for a second after a hit:** an effect of `ouranos_effects`, or a timer of your own.

## Compatible Versions

| Bevy | `ouranos_health` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
