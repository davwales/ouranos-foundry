//! One small game out of many crates. None of them knows another: every rule that joins two of them
//! is a system of the game. Those are all in one place here, from `use_abilities` on.

use avian2d::prelude::*;
use bevy::prelude::*;
use demos::{Attacks, Log, Readout, demo, palette};
use ouranos_abilities::{AbilitiesPlugin, AbilitiesSystems, AbilityDef, AbilityReportKind, free};
use ouranos_camera::{CameraBounds, CameraFollow, CameraRigPlugin, CameraShake};
use ouranos_combat::{CombatPlugin, Projectile};
use ouranos_effects::{Apply, EffectDef, EffectReportKind, EffectsPlugin, EffectsSystems};
use ouranos_health::{Health, HealthPlugin, HealthReport};
use ouranos_loot::{LootEntry, LootTable};
use ouranos_quests::{QuestDef, QuestReportKind, QuestsPlugin};
use ouranos_rng::{Draw, SeededRng};
use ouranos_stats::{Modifier, StatDef, StatsPlugin};

const ROOM: Vec2 = Vec2::new(1600.0, 900.0);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Team {
    Heroes,
    Monsters,
}

/// What a hit carries in this game.
#[derive(Clone, Copy, Debug)]
struct Blow {
    damage: f32,
    burns: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ability {
    Sword,
    Fireball,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    Burning,
    Rage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stat {
    Strength,
    MaxHealth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Quest {
    FirstBlood,
    Champion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Goal {
    DefeatMonster,
}

/// What a monster drops.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
enum Item {
    Heart,
    Rage,
}

// Every crate is given the types of this game once. Whoever hurts or burns somebody is an entity.
type Abilities = ouranos_abilities::Abilities<Ability>;
type AbilitiesMut<'w, 's> = ouranos_abilities::AbilitiesMut<'w, 's, Ability>;
type AbilityDefs = ouranos_abilities::AbilityDefs<Ability>;
type AbilityMessage = ouranos_abilities::AbilityMessage<Ability>;
type CombatMessage = ouranos_combat::CombatMessage<Blow>;
type CombatMut<'w, 's> = ouranos_combat::CombatMut<'w, 's, Blow, Team>;
type Hitbox = ouranos_combat::Hitbox<Blow, Team>;
type Hurtbox = ouranos_combat::Hurtbox<Team>;
type EffectDefs = ouranos_effects::EffectDefs<Effect>;
type EffectMessage = ouranos_effects::EffectMessage<Effect, Entity>;
type Effects = ouranos_effects::Effects<Effect, Entity>;
type EffectsMut<'w, 's> = ouranos_effects::EffectsMut<'w, 's, Effect, Entity>;
type HealthMessage = ouranos_health::HealthMessage<Entity>;
type HealthMut<'w, 's> = ouranos_health::HealthMut<'w, 's, Entity>;
type QuestDefs = ouranos_quests::QuestDefs<Quest, Goal>;
type QuestMessage = ouranos_quests::QuestMessage<Quest, Goal>;
type Quests = ouranos_quests::Quests<Quest, Goal>;
type QuestsMut<'w, 's> = ouranos_quests::QuestsMut<'w, 's, Quest, Goal>;
type StatDefs = ouranos_stats::StatDefs<Stat>;
/// Only effects give modifiers here, so the effect is the source.
type Stats = ouranos_stats::Stats<Stat, Effect>;
type StatsMut<'w, 's> = ouranos_stats::StatsMut<'w, 's, Stat, Effect>;

#[derive(PhysicsLayer, Clone, Copy, Default)]
enum Layer {
    #[default]
    Wall,
    Body,
    Hitbox,
}

#[derive(Component)]
struct Player {
    /// The way they last walked.
    facing: Vec2,
    /// Where the next fireball goes.
    throw: Vec2,
}

/// Turns to where the player strikes, with the sword on it.
#[derive(Component)]
struct Arm;

#[derive(Component)]
struct Sword;

#[derive(Component)]
struct Monster;

#[derive(Resource)]
struct Dungeon {
    drops: LootTable<Item>,
    rng: SeededRng,
    next_monster: Timer,
}

fn main() {
    let abilities = AbilityDefs::new([
        (Ability::Sword, AbilityDef::new().cooldown(0.35)),
        (
            Ability::Fireball,
            AbilityDef::new().cooldown(2.0).charges(3),
        ),
    ])
    .expect("the abilities are defined above");
    let effects = EffectDefs::new([
        (Effect::Burning, EffectDef::timed(3.0).tick_every(0.5)),
        (Effect::Rage, EffectDef::timed(6.0)),
    ])
    .expect("the effects are defined above");
    let stats = StatDefs::new([
        (Stat::Strength, StatDef::new(15.0)),
        (Stat::MaxHealth, StatDef::new(100.0).min(1.0)),
    ])
    .expect("the stats are defined above");
    let quests = QuestDefs::new([
        (
            Quest::FirstBlood,
            QuestDef::new([(Goal::DefeatMonster, 3.0)]),
        ),
        (
            Quest::Champion,
            QuestDef::new([(Goal::DefeatMonster, 15.0)]),
        ),
    ])
    .expect("the quests are defined above");
    let drops = LootTable::pick(
        1..=1,
        [
            (30.0, LootEntry::Nothing),
            (40.0, LootEntry::One(Item::Heart)),
            (30.0, LootEntry::One(Item::Rage)),
        ],
    )
    .expect("the drops are defined above");

    demo(
        "Arena",
        "W A S D  walk\n\
         Left click or J  sword: as strong as you are\n\
         Right click or K  fireball: three of them, and it burns\n\
         A click goes to the mouse, J and K the way you walk\n\
         R  get up again\n\
         Green heals. Purple is rage: twice the strength, and what you hurt heals you.\n\
         Each quest makes you tougher for good",
    )
    .add_plugins((
        PhysicsPlugins::default().with_length_unit(50.0),
        AbilitiesPlugin::<Ability>::new(abilities),
        CameraRigPlugin,
        CombatPlugin::<Blow, Team>::new_2d(),
        EffectsPlugin::<Effect, Entity>::new(effects),
        HealthPlugin::<Entity>::default(),
        QuestsPlugin::new(quests),
        StatsPlugin::new(stats),
    ))
    .insert_resource(Gravity::ZERO)
    .insert_resource(Dungeon {
        drops,
        rng: SeededRng::new(6, 0),
        next_monster: Timer::from_seconds(1.2, TimerMode::Repeating),
    })
    .add_systems(Startup, (setup, start_quests).chain())
    .add_systems(Update, (act, (draw, read_out)).chain())
    .add_systems(
        FixedUpdate,
        (
            (walk, send_monsters, chase),
            use_abilities,
            hits_hurt,
            fire_hurts,
            rage_steals_life,
            pick_up,
            falling_and_getting_up,
            quests_reward,
            effects_change_stats,
            stats_change_health,
            pain_shakes_the_camera,
        )
            .chain()
            .after(AbilitiesSystems)
            .after(EffectsSystems),
    )
    .run();
}

// Where the crates meet. The first system reads what the player did, and each one after it can act
// on what the ones before it did, all in the same step.

/// Abilities to combat. The strength is that of the moment, so rage counts.
fn use_abilities(
    mut commands: Commands,
    mut messages: MessageReader<AbilityMessage>,
    mut combat: CombatMut,
    defs: Res<StatDefs>,
    player: Single<(Entity, &Player, &Transform, &Stats)>,
    sword: Single<Entity, With<Sword>>,
) {
    let (player, aims, at, stats) = *player;
    for AbilityMessage { report, .. } in messages.read() {
        if !matches!(report.kind, AbilityReportKind::Activated { .. }) {
            continue;
        }
        match report.id {
            Ability::Sword => {
                if let Some(mut hitbox) = combat.hitbox_mut(*sword) {
                    hitbox.payload.damage = stats.value(&defs, &Stat::Strength);
                }
                combat.swing(*sword, 0.12);
            }
            Ability::Fireball => {
                commands.spawn((
                    Hitbox::new(Blow {
                        damage: 10.0,
                        burns: true,
                    })
                    .team(Team::Heroes)
                    .by(player),
                    Projectile::new_2d(aims.throw * 700.0),
                    Collider::circle(9.0),
                    CollisionLayers::new(Layer::Hitbox, [Layer::Body, Layer::Wall]),
                    TransformInterpolation,
                    Sprite::from_color(palette::ACCENT, Vec2::splat(16.0)),
                    Transform::from_translation(at.translation.with_z(2.0)),
                ));
            }
        }
    }
}

/// Combat to health and effects.
fn hits_hurt(
    mut messages: MessageReader<CombatMessage>,
    mut health: HealthMut,
    mut effects: EffectsMut,
) {
    for message in messages.read() {
        let CombatMessage::Hit(hit) = message else {
            continue;
        };
        health.by(hit.source).damage(hit.target, hit.payload.damage);
        if hit.payload.burns {
            effects.apply(hit.target, Apply::new(Effect::Burning).by(hit.source));
        }
    }
}

/// Effects to health. A burn remembers who lit it, so it counts as theirs.
fn fire_hurts(mut messages: MessageReader<EffectMessage>, mut health: HealthMut) {
    for EffectMessage { entity, report } in messages.read() {
        if report.id == Effect::Burning
            && report.kind == EffectReportKind::Ticked
            && let Some(source) = report.source
        {
            health.by(source).damage(*entity, 4.0);
        }
    }
}

/// Health to health, which needs a `ParamSet`: `HealthMut` writes the messages that are read here.
fn rage_steals_life(
    mut params: ParamSet<(MessageReader<HealthMessage>, HealthMut)>,
    effects: Query<&Effects>,
    mut log: ResMut<Log>,
) {
    let mut stolen = Vec::new();
    for message in params.p0().read() {
        if let (HealthReport::Damaged(amount), Some(source)) = (message.report, message.source)
            && effects.get(source).is_ok_and(|on| on.has(&Effect::Rage))
        {
            stolen.push((source, amount / 3.0));
        }
    }
    for (source, amount) in stolen {
        let gained = params.p1().heal(source, amount);
        if gained > 0.0 {
            log.add(format!("stolen: +{gained:.0} health"));
        }
    }
}

fn pick_up(
    mut commands: Commands,
    mut health: HealthMut,
    mut effects: EffectsMut,
    player: Single<(Entity, &Transform), With<Player>>,
    items: Query<(Entity, &Item, &Transform)>,
    mut log: ResMut<Log>,
) {
    let (player, at) = *player;
    if health.get(player).is_none_or(Health::is_dead) {
        return;
    }
    for (entity, item, lies) in &items {
        if at.translation.xy().distance(lies.translation.xy()) < 36.0 {
            match item {
                Item::Heart => {
                    let gained = health.heal(player, 25.0);
                    log.add(format!("a heart: +{gained:.0} health"));
                }
                Item::Rage => {
                    effects.apply(player, Effect::Rage);
                    log.add("rage!");
                }
            }
            commands.entity(entity).despawn();
        }
    }
}

/// Health to quests, loot, abilities and combat.
fn falling_and_getting_up(
    mut commands: Commands,
    mut messages: MessageReader<HealthMessage>,
    mut quests: QuestsMut,
    mut abilities: AbilitiesMut,
    mut combat: CombatMut,
    mut dungeon: ResMut<Dungeon>,
    player: Single<Entity, With<Player>>,
    monsters: Query<&Transform, With<Monster>>,
    mut log: ResMut<Log>,
) {
    for message in messages.read() {
        match message.report {
            HealthReport::Died if message.entity == *player => {
                abilities.change(*player, |abilities, _| abilities.set_enabled(false));
                combat.make_invulnerable(*player, f64::INFINITY);
                log.add("you fall: R gets you up");
            }
            HealthReport::Revived => {
                abilities.change(message.entity, |abilities, _| abilities.set_enabled(true));
                combat.end_invulnerability(message.entity);
            }
            HealthReport::Died => {
                let Ok(at) = monsters.get(message.entity) else {
                    continue;
                };
                commands.entity(message.entity).try_despawn();
                quests.count(*player, &Goal::DefeatMonster, 1.0);

                let Dungeon { drops, rng, .. } = &mut *dungeon;
                for loot in drops.roll(rng) {
                    let color = match loot.item {
                        Item::Heart => palette::FRIEND,
                        Item::Rage => palette::MAGIC,
                    };
                    commands.spawn((
                        loot.item,
                        Sprite::from_color(color, Vec2::splat(18.0)),
                        Transform::from_translation(at.translation.with_z(0.5)),
                    ));
                }
            }
            _ => {}
        }
    }
}

/// Quests to stats.
fn quests_reward(
    mut messages: MessageReader<QuestMessage>,
    mut stats: StatsMut,
    mut log: ResMut<Log>,
) {
    for QuestMessage { entity, report } in messages.read() {
        if report.kind == QuestReportKind::Completed {
            log.add(format!("{:?} is done: +50 max health", report.id));
            stats.change(*entity, |stats, defs| {
                let base = stats.base(defs, &Stat::MaxHealth);
                stats.set_base(Stat::MaxHealth, base + 50.0);
            });
        }
    }
}

/// Effects to stats. It looks at what is active now and not at messages, so it is also right for a
/// character that was just loaded.
fn effects_change_stats(changed: Query<(Entity, &Effects), Changed<Effects>>, mut stats: StatsMut) {
    for (entity, effects) in &changed {
        let rage = effects
            .has(&Effect::Rage)
            .then_some(Modifier::multiply(Stat::Strength, 2.0));
        stats.set_modifiers(entity, Effect::Rage, rage);
    }
}

/// Stats to health, once after everything that changes stats.
fn stats_change_health(
    defs: Res<StatDefs>,
    changed: Query<(Entity, &Stats), Changed<Stats>>,
    mut health: HealthMut,
) {
    for (entity, stats) in &changed {
        health.set_max(entity, stats.value(&defs, &Stat::MaxHealth));
    }
}

/// Health to the camera.
fn pain_shakes_the_camera(
    mut messages: MessageReader<HealthMessage>,
    player: Single<Entity, With<Player>>,
    mut shake: Single<&mut CameraShake>,
) {
    for message in messages.read() {
        if message.entity == *player && matches!(message.report, HealthReport::Damaged(_)) {
            shake.add_trauma(0.45);
        }
    }
}

// The rest is the game itself: a room, a player and monsters.

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let thick = 20.0;
    for side in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
        let along = side.perp().abs() * ROOM + side.abs() * thick;
        commands.spawn((
            RigidBody::Static,
            Collider::rectangle(along.x, along.y),
            CollisionLayers::new(Layer::Wall, Layer::Body),
            Sprite::from_color(palette::MUTED, along),
            Transform::from_translation((side * (ROOM - thick) / 2.0).extend(0.0)),
        ));
    }
    // Something to see the camera move by.
    for x in -4..=4 {
        for y in -2..=2 {
            commands.spawn((
                Sprite::from_color(palette::SURFACE, Vec2::splat(6.0)),
                Transform::from_xyz(x as f32 * 170.0, y as f32 * 170.0, -1.0),
            ));
        }
    }

    let player = commands
        .spawn((
            Player {
                facing: Vec2::X,
                throw: Vec2::X,
            },
            Abilities::new([Ability::Sword, Ability::Fireball]),
            Effects::default(),
            Health::new(100.0),
            Quests::default(),
            Stats::default(),
            Hurtbox::default()
                .team(Team::Heroes)
                .invulnerable_after_hit(0.5),
            body(20.0),
            Mesh2d(meshes.add(Circle::new(20.0))),
            MeshMaterial2d(materials.add(palette::PLAYER)),
            Transform::from_xyz(0.0, 0.0, 1.0),
            children![(
                Arm,
                Transform::default(),
                Visibility::default(),
                children![(
                    Sword,
                    Hitbox::new(Blow {
                        damage: 0.0,
                        burns: false,
                    })
                    .team(Team::Heroes)
                    .inactive(),
                    Collider::rectangle(70.0, 100.0),
                    Sensor,
                    CollisionLayers::new(Layer::Hitbox, Layer::Body),
                    Sprite::from_color(palette::TEXT.with_alpha(0.5), Vec2::new(70.0, 100.0)),
                    Transform::from_xyz(55.0, 0.0, 0.0),
                )],
            )],
        ))
        .id();

    commands.spawn((
        Camera2d,
        CameraFollow::new(player),
        CameraBounds::new_2d(Rect::from_center_size(Vec2::ZERO, ROOM)),
        CameraShake::new(Vec2::splat(14.0), 0.0),
    ));
}

/// A body that is pushed by others, and is itself what can be hit.
fn body(radius: f32) -> impl Bundle {
    (
        RigidBody::Dynamic,
        LockedAxes::ROTATION_LOCKED,
        Collider::circle(radius),
        CollisionLayers::new(Layer::Body, [Layer::Body, Layer::Wall]),
        TransformInterpolation,
    )
}

fn start_quests(mut quests: QuestsMut, player: Single<Entity, With<Player>>) {
    quests.change(*player, |quests, defs| quests.start_all(defs));
}

fn act(
    keys: Res<ButtonInput<KeyCode>>,
    attacks: Attacks,
    mut player: Single<(Entity, &mut Player, &Transform)>,
    mut arm: Single<&mut Transform, (With<Arm>, Without<Player>)>,
    mut abilities: AbilitiesMut,
    mut health: HealthMut,
    mut log: ResMut<Log>,
) {
    let (entity, player, at) = &mut *player;
    let way = |click, key| attacks.way(click, key, at.translation, player.facing);
    let (strike, throw) = (
        way(MouseButton::Left, KeyCode::KeyJ),
        way(MouseButton::Right, KeyCode::KeyK),
    );
    // Too early is no news for a sword.
    if let Some(way) = strike
        && abilities.activate(*entity, &Ability::Sword, free).is_ok()
    {
        arm.rotation = Quat::from_rotation_z(way.to_angle());
    }
    if let Some(way) = throw {
        match abilities.activate(*entity, &Ability::Fireball, free) {
            Ok(_) => player.throw = way,
            Err(refusal) => log.add(format!("no fireball: {refusal:?}")),
        }
    }
    if keys.just_pressed(KeyCode::KeyR) {
        health.revive(*entity, 60.0);
    }
}

fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    mut player: Single<(&mut Player, &Health, &mut LinearVelocity)>,
) {
    let axis = |minus, plus| {
        f32::from(i8::from(keys.pressed(plus))) - f32::from(i8::from(keys.pressed(minus)))
    };
    let way = Vec2::new(
        axis(KeyCode::KeyA, KeyCode::KeyD),
        axis(KeyCode::KeyS, KeyCode::KeyW),
    )
    .normalize_or_zero();

    let (player, health, velocity) = &mut *player;
    if health.is_dead() {
        velocity.0 = Vec2::ZERO;
        return;
    }
    velocity.0 = way * 230.0;
    if way != Vec2::ZERO {
        player.facing = way;
    }
}

fn send_monsters(
    mut commands: Commands,
    time: Res<Time>,
    mut dungeon: ResMut<Dungeon>,
    monsters: Query<(), With<Monster>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    if !dungeon.next_monster.tick(time.delta()).just_finished() || monsters.iter().len() >= 8 {
        return;
    }
    let side = if dungeon.rng.chance(0.5) { 1.0 } else { -1.0 };
    let place = Vec3::new(side * 700.0, dungeon.rng.between(-350.0, 350.0), 1.0);
    let radius = 18.0;
    commands.spawn((
        Monster,
        Effects::default(),
        Health::new(30.0),
        Hurtbox::default().team(Team::Monsters),
        body(radius),
        Mesh2d(meshes.add(Circle::new(radius))),
        MeshMaterial2d(materials.add(palette::ENEMY)),
        Transform::from_translation(place),
        // It hurts by touch, so a hitbox reaches a little beyond it.
        children![(
            Hitbox::new(Blow {
                damage: 12.0,
                burns: false,
            })
            .team(Team::Monsters)
            .rehit_every(0.8),
            Collider::circle(radius + 5.0),
            Sensor,
            CollisionLayers::new(Layer::Hitbox, Layer::Body),
        )],
    ));
}

fn chase(
    player: Single<(&Transform, &Health), With<Player>>,
    mut monsters: Query<(&Transform, &mut LinearVelocity), With<Monster>>,
) {
    let (goal, health) = *player;
    for (at, mut velocity) in &mut monsters {
        let way = (goal.translation - at.translation).xy().normalize_or_zero();
        // They walk away from someone who is down.
        velocity.0 = way * if health.is_dead() { -60.0 } else { 95.0 };
    }
}

fn draw(
    mut gizmos: Gizmos,
    characters: Query<(&Transform, &Health, &Effects, Has<Player>)>,
    mut sword: Single<(&Hitbox, &mut Visibility), With<Sword>>,
) {
    let (hitbox, visibility) = &mut *sword;
    **visibility = if hitbox.is_active() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    for (at, health, effects, is_player) in &characters {
        let at = at.translation.xy();
        let left = at + Vec2::new(-22.0, 32.0);
        let color = if is_player {
            palette::PLAYER
        } else {
            palette::ENEMY
        };
        gizmos.line_2d(left, left + Vec2::X * 44.0, palette::SURFACE);
        gizmos.line_2d(left, left + Vec2::X * 44.0 * health.fraction(), color);
        for effect in effects.iter() {
            let color = match effect.id() {
                Effect::Burning => palette::ACCENT,
                Effect::Rage => palette::MAGIC,
            };
            gizmos.circle_2d(at, 25.0, color);
        }
    }
}

fn read_out(
    player: Single<(&Health, &Stats, &Effects, &Abilities, &Quests)>,
    (abilities, stats, quests): (Res<AbilityDefs>, Res<StatDefs>, Res<QuestDefs>),
    mut readout: ResMut<Readout>,
) {
    let (health, has, effects, can, log) = *player;
    let rage = effects
        .get(&Effect::Rage)
        .and_then(|rage| rage.remaining())
        .map_or(String::new(), |left| format!("   Rage {left:.1} s"));
    let mut text = format!(
        "Health {:.0} of {:.0}   Strength {}{rage}   Fireballs {}",
        health.current(),
        health.max(),
        has.value(&stats, &Stat::Strength),
        can.charges(&abilities, &Ability::Fireball),
    );
    for quest in log.active() {
        for (_, progress) in log.progress(&quests, quest) {
            text += &format!(
                "\n{quest:?}: {} of {} monsters",
                progress.value, progress.target
            );
        }
    }
    readout.0 = text;
}
