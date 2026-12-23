# ouranos_combat

Swords, arrows, spikes and dodges, on [Avian](https://github.com/avianphysics/avian) physics. The
crate finds out who hits whom, and how often. What a hit does is up to the game.

```rust
use avian2d::prelude::*;
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use bevy_math::Vec2;
use bevy_transform::prelude::*;
use ouranos_combat::{CombatPlugin, Projectile};

#[derive(Clone, Copy, PartialEq)]
enum Team {
    Player,
    Monster,
}

#[derive(Clone)]
struct Blow {
    damage: f32,
}

// Name the types once, and the rest of the game reads easily.
type Hitbox = ouranos_combat::Hitbox<Blow, Team>;
type Hurtbox = ouranos_combat::Hurtbox<Team>;
type CombatMut<'w, 's> = ouranos_combat::CombatMut<'w, 's, Blow, Team>;
type CombatMessage = ouranos_combat::CombatMessage<Blow>;

#[derive(Component)]
struct Life(f32);

#[derive(Component)]
struct Sword;

fn setup(mut commands: Commands) {
    commands.spawn((
        Life(100.0),
        Transform::default(),
        children![
            (
                Hurtbox::default().team(Team::Player).invulnerable_after_hit(0.5),
                Collider::circle(12.0),
                Sensor,
            ),
            (
                Sword,
                Hitbox::new(Blow { damage: 25.0 }).team(Team::Player).inactive(),
                Collider::circle(20.0),
                Sensor,
                Transform::from_xyz(30.0, 0.0, 0.0),
            ),
        ],
    ));
}

fn attack(mut combat: CombatMut, sword: Single<Entity, With<Sword>>) {
    combat.swing(*sword, 0.15);
}

fn shoot(mut commands: Commands, player: Single<(Entity, &Transform), With<Life>>) {
    let (player, transform) = *player;
    commands.spawn((
        Hitbox::new(Blow { damage: 10.0 }).team(Team::Player).by(player),
        Projectile::new_2d(Vec2::X * 900.0).range(1200.0),
        Collider::circle(4.0),
        *transform,
    ));
}

fn hurt(mut messages: MessageReader<CombatMessage>, mut lives: Query<&mut Life>) {
    for message in messages.read() {
        if let CombatMessage::Hit(hit) = message {
            if let Ok(mut life) = lives.get_mut(hit.target) {
                life.0 -= hit.payload.damage;
            }
        }
    }
}

App::new()
    .add_plugins((PhysicsPlugins::default(), CombatPlugin::<Blow, Team>::new_2d()))
    .add_systems(Startup, setup)
    .add_systems(FixedUpdate, (attack, shoot, hurt));
```

Turn on the feature `avian2d` or `avian3d`, and use `new_2d` or `new_3d` to match.

## Pieces

| Type | For |
|---|---|
| `Hitbox` | What hits: its payload, team, source, and `rehit_every`. A component next to a `Collider`. |
| `Hurtbox` | What can be hit: its team, owner, and `invulnerable_after_hit`. A component next to a `Collider`. |
| `Projectile` | Makes a hitbox fly: `velocity`, `range`, `lifetime`, `pierce`. A component. |
| `CombatRoot` | Marks a character that is a child of a level. A component without data. |
| `CombatMut` | Swings, hits and protects from any system. A system parameter. |
| `CombatMessage` | What happened. `Hit` is the one that hurts. |

- **A swing:** `combat.swing(sword, 0.15)`. For a stronger third blow, change
  `combat.hitbox_mut(sword)` first.
- **Spikes, or the touch of a ghost:** a hitbox that stays on, with `.rehit_every(0.8)`.
- **An arrow:** spawn it, and it flies. An arc or a homing missile changes its `velocity` in
  `FixedUpdate`. It isn't turned to where it flies, so spawn it turned.
- **A ray or a spell:** `combat.hit(gun, hurtbox, point)`, for a gun whose `Hitbox` is `.inactive()`
  and has no collider. It lands every time you call it, if teams and invulnerability allow.
- **A dodge:** `combat.make_invulnerable(hurtbox, 0.4)`. To blink, ask `is_invulnerable()`.
- **Knockback:** push `hit.target` away from `hit.source`, or from `hit.at`.

## Semantics

- **Teams:** different teams hit each other. No team hits everyone, and everyone hits it.
- **Nobody hits themselves.** `hit.source` is who is credited: the one named with `.by(…)`, or else
  the topmost parent of the hitbox. `hit.target` is whose hurtbox it is: the one named with
  `.of(…)`, or else its topmost parent. If these are the same, there is no hit.
- **If your characters are children of a level,** put a `CombatRoot` on each of them, and on
  barrels too. The nearest one above a hitbox or a hurtbox then counts as its topmost parent.
  Without it that would be the level, and nobody hits anybody. If they have different teams, a
  warning says so.
- **Once per swing.** A swing hits each hurtbox once. With `rehit_every` it hits whoever is still
  there again, each on their own clock. Swinging again starts afresh, also in the middle of a swing.
- **A refused hit isn't used up.** An invulnerable target is not hit, and nothing is announced. A
  hitbox that is still there hits it as soon as it is vulnerable again.
- **Invulnerability** is never shortened by a new window. It is announced once when it starts and
  once when it ends.
- **Time** is that of the physics: it stands still while they are paused. A swing hits in at least
  one step, and what lasts half a second at 60 steps per second lasts 30 of them.
- **Positions** are those at the start of the physics step. So a hitbox that is moved and swung in
  `FixedUpdate` hits where it is now, and what it already overlaps.
- **The order in one step:** the swings, then the projectiles, then time passes. Hitboxes take turns
  in the order of their entities. A swing hits in the order of its targets' entities, a projectile
  in the order it reaches them.
- **Messages** come after the whole step, and everyone in them may be gone when you read them. Read
  them in `Update` or `FixedUpdate`, or in `FixedPostUpdate` after `PhysicsSystems::StepSimulation`
  to react in the same step.
- **One system can't read `CombatMessage` and use `CombatMut`,** because `CombatMut` writes those
  messages. Bevy panics when it starts. Use two systems, one after the other.

## Layers

A hitbox finds what is on the layers its `CollisionLayers` filter for. What the other one filters
for doesn't matter. Without `CollisionLayers`, it finds everything.

- **What a projectile finds** is a target if it is a `Hurtbox`. Anything else is a wall, unless it is
  a `Sensor` or belongs to who shot it, as named with `.by(…)` or marked with `CombatRoot`.
- **The body around a hurtbox is a wall too.** If a character has a body and a smaller hurtbox in it,
  give bodies a layer that projectiles don't filter for. If the body is itself the `Hurtbox`,
  nothing needs to be done.
- **Make hitboxes and hurtboxes `Sensor`s,** or they push things. A projectile becomes one by itself.

## Projectiles

- **It sweeps** its collider along the whole way of a step. However fast, it hits a thin target and
  stops at a wall. A swing doesn't sweep: make its collider as large as the whole swing.
- **It flies through** whoever refuses the hit: an ally, or a dodge. That uses up no `pierce`.
- **It starts inside a wall:** then it hits the hurtboxes it touches there, and is `Blocked`.
- **It ends** when it has landed `pierce` hits (1 unless you say otherwise), is `Blocked` by a wall,
  or has `Expired`: after its `range`, or its `lifetime` of ten seconds.
- **The crate despawns it then,** so the message has all there is to know. To blow up on a wall, read
  `payload`, `source` and `at` from `Blocked`. To leave an arrow in it, spawn a picture of one.

## Extending

- **Block:** a hit can't be refused once it is announced, but you decide what it costs. Take half
  the damage in the system that reads the `Hit`, if the target holds up a shield.
- **Parry:** the same, with no damage, and `hit.source` staggers. Making the target invulnerable
  works as well, but then nobody hears of the hit.
- **Critical hits, falloff, resistance:** work them out where you read the `Hit`, from its payload,
  its target and `at`.
- **Another physics engine:** use `CombatPlugin::without_physics(FixedUpdate)`, and tell `CombatMut`
  what touches, with `touch` and `fly`.

## Compatible Versions

| Bevy | `ouranos_combat` | Avian | Branch |
|---|---|---|---|
| 0.20 | 0.1 | 0.8 | `bevy-0.20` |
