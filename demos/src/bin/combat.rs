//! A sword, a bow, a dodge, and a room full of things that hurt. Life is this demo's own.

use avian2d::prelude::*;
use bevy::prelude::*;
use demos::{Attacks, Log, Readout, demo, palette};
use ouranos_combat::{CombatPlugin, Projectile};

const WALK: f32 = 210.0;
const DODGE: f32 = 620.0;
const DODGE_TIME: f64 = 0.3;
const SWING_TIME: f64 = 0.18;
const FULL_LIFE: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Team {
    Heroes,
    Monsters,
}

/// What a hit carries in this game.
#[derive(Clone, Debug)]
struct Blow {
    weapon: &'static str,
    damage: f32,
}

type Hitbox = ouranos_combat::Hitbox<Blow, Team>;
type Hurtbox = ouranos_combat::Hurtbox<Team>;
type CombatMut<'w, 's> = ouranos_combat::CombatMut<'w, 's, Blow, Team>;
type CombatMessage = ouranos_combat::CombatMessage<Blow>;

#[derive(PhysicsLayer, Clone, Copy, Default)]
enum Layer {
    #[default]
    Wall,
    Body,
    Hurtbox,
    Hitbox,
}

#[derive(Component)]
struct Fighter {
    name: &'static str,
    life: f32,
    color: Color,
    /// How long it still shows that it was hit.
    flash: f32,
}

#[derive(Component)]
struct Player {
    /// The way they last walked.
    facing: Vec2,
    dodging: f32,
}

/// Turns to where the player looks or strikes, with the sword on it.
#[derive(Component)]
struct Arm;

#[derive(Component)]
struct Sword;

/// The blade that is seen. What it hits is the hitbox, which is as large as the whole swing.
#[derive(Component)]
struct Blade {
    swung: f32,
}

/// Walks up and down between these two heights.
#[derive(Component)]
struct Patrol(f32, f32);

#[derive(Component)]
struct Archer(Timer);

/// The number that rises from a hit.
#[derive(Component)]
struct Number(f32);

fn main() {
    demo(
        "Combat",
        "W A S D  walk\n\
         Left click or J  sword: hits everyone in its reach once\n\
         Right click or K  bow: through your ally, through a monster, and into the next\n\
         A click goes to the mouse, J and K the way you walk\n\
         Space  dodge: run through spikes and arrows, nothing hits you\n\
         Red is on the other side. Spikes hurt everyone, again and again",
    )
    .add_plugins((
        PhysicsPlugins::default().with_length_unit(50.0),
        CombatPlugin::<Blow, Team>::new_2d(),
    ))
    .insert_resource(Gravity::ZERO)
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (
            ((walk, fight).chain(), patrol, shoot_back),
            (react, get_up).chain(),
            (show_fighters, show_blade, show_numbers),
            read_out,
        )
            .chain(),
    )
    .add_systems(PostUpdate, draw_boxes.after(TransformSystems::Propagate))
    .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);

    let mut rectangle = |x: f32, y: f32, size: Vec2, color| {
        (
            Mesh2d(meshes.add(Rectangle::from_size(size))),
            MeshMaterial2d(materials.add(color)),
            Transform::from_xyz(x, y, 0.0),
        )
    };
    for (x, y, width, height) in [
        (-140.0, 130.0, 940.0, 16.0),
        (-140.0, -270.0, 940.0, 16.0),
        (-602.0, -70.0, 16.0, 400.0),
        (322.0, -70.0, 16.0, 400.0),
        (170.0, -20.0, 24.0, 130.0),
    ] {
        let size = Vec2::new(width, height);
        commands.spawn((
            rectangle(x, y, size, palette::MUTED),
            RigidBody::Static,
            Collider::rectangle(width, height),
            CollisionLayers::new(Layer::Wall, Layer::Body),
        ));
    }

    let field = Vec2::new(150.0, 110.0);
    commands.spawn((
        Name::new("Spikes"),
        Hitbox::new(Blow {
            weapon: "spikes",
            damage: 8.0,
        })
        .rehit_every(0.6),
        rectangle(-330.0, -190.0, field, palette::MAGIC.with_alpha(0.25)),
        Collider::rectangle(field.x, field.y),
        Sensor,
        CollisionLayers::new(Layer::Hitbox, Layer::Hurtbox),
    ));

    let blade = (
        Blade { swung: 1.0 },
        rectangle(0.0, 0.0, Vec2::new(62.0, 6.0), palette::TEXT),
    );

    let mut fighter = |name, x, y, team| {
        let color = match (name, team) {
            ("You", _) => palette::PLAYER,
            (_, Team::Heroes) => palette::FRIEND,
            (_, Team::Monsters) => palette::ENEMY,
        };
        (
            Name::new(name),
            Fighter {
                name,
                life: FULL_LIFE,
                color,
                flash: 0.0,
            },
            Mesh2d(meshes.add(Circle::new(22.0))),
            MeshMaterial2d(materials.add(color)),
            Transform::from_xyz(x, y, 1.0),
            RigidBody::Kinematic,
            Collider::circle(22.0),
            // Arrows leave this layer out, so that they reach the hurtbox inside.
            CollisionLayers::new(Layer::Body, [Layer::Body, Layer::Wall]),
        )
    };
    let hurtbox = |team| {
        (
            Hurtbox::default().team(team).invulnerable_after_hit(0.35),
            Collider::circle(17.0),
            Sensor,
            CollisionLayers::new(Layer::Hurtbox, LayerMask::NONE),
        )
    };

    commands
        .spawn((
            fighter("You", -500.0, -20.0, Team::Heroes),
            Player {
                facing: Vec2::X,
                dodging: 0.0,
            },
        ))
        .insert((
            RigidBody::Dynamic,
            LockedAxes::ROTATION_LOCKED,
            TransformInterpolation,
        ))
        .with_children(|player| {
            player.spawn(hurtbox(Team::Heroes));
            player
                .spawn((Arm, Transform::default(), Visibility::default()))
                .with_children(|arm| {
                    arm.spawn((
                        Sword,
                        Hitbox::new(Blow {
                            weapon: "sword",
                            damage: 25.0,
                        })
                        .team(Team::Heroes)
                        .inactive(),
                        Collider::rectangle(64.0, 100.0),
                        Sensor,
                        CollisionLayers::new(Layer::Hitbox, Layer::Hurtbox),
                        Transform::from_xyz(52.0, 0.0, 0.0),
                    ));
                    arm.spawn(blade);
                });
        });

    for (name, x, y, team) in [
        ("Ally", -190.0, -20.0, Team::Heroes),
        ("Ogre", 10.0, -20.0, Team::Monsters),
        ("Troll", 90.0, -20.0, Team::Monsters),
        ("Coward", 250.0, -20.0, Team::Monsters),
    ] {
        commands
            .spawn(fighter(name, x, y, team))
            .with_child(hurtbox(team));
    }

    commands
        .spawn((
            fighter("Archer", 40.0, -220.0, Team::Monsters),
            Archer(Timer::from_seconds(2.0, TimerMode::Repeating)),
        ))
        .with_child(hurtbox(Team::Monsters));

    // It hurts by touch, so it has a hitbox around it as well.
    commands
        .spawn((
            fighter("Ghost", -330.0, 60.0, Team::Monsters),
            Patrol(-215.0, 90.0),
            LinearVelocity(Vec2::NEG_Y * 70.0),
            TransformInterpolation,
        ))
        .with_child(hurtbox(Team::Monsters))
        .with_child((
            Hitbox::new(Blow {
                weapon: "touch",
                damage: 15.0,
            })
            .team(Team::Monsters)
            .rehit_every(0.8),
            Collider::circle(26.0),
            Sensor,
            CollisionLayers::new(Layer::Hitbox, Layer::Hurtbox),
        ));
}

fn walk(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut player: Single<(&mut Player, &mut LinearVelocity)>,
    mut arm: Single<&mut Transform, With<Arm>>,
    sword: Single<&Hitbox, With<Sword>>,
) {
    let axis = |minus, plus| {
        f32::from(i8::from(keys.pressed(plus))) - f32::from(i8::from(keys.pressed(minus)))
    };
    let way = Vec2::new(
        axis(KeyCode::KeyA, KeyCode::KeyD),
        axis(KeyCode::KeyS, KeyCode::KeyW),
    )
    .normalize_or_zero();

    let (player, velocity) = &mut *player;
    player.dodging -= time.delta_secs();
    if player.dodging > 0.0 {
        velocity.0 = player.facing * DODGE;
        return;
    }
    velocity.0 = way * WALK;
    if way != Vec2::ZERO {
        player.facing = way;
        // A swing ends where it was aimed.
        if !sword.is_active() {
            arm.rotation = Quat::from_rotation_z(way.to_angle());
        }
    }
}

fn fight(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    attacks: Attacks,
    mut player: Single<(Entity, &mut Player, &Transform, &Children)>,
    mut arm: Single<&mut Transform, (With<Arm>, Without<Player>)>,
    sword: Single<Entity, With<Sword>>,
    mut blade: Single<&mut Blade>,
    mut combat: CombatMut,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<ColorMaterial>>,
) {
    let (entity, player, at, children) = &mut *player;
    let way = |click, key| attacks.way(click, key, at.translation, player.facing);
    let (strike, shot) = (
        way(MouseButton::Left, KeyCode::KeyJ),
        way(MouseButton::Right, KeyCode::KeyK),
    );
    if let Some(way) = strike {
        arm.rotation = Quat::from_rotation_z(way.to_angle());
        combat.swing(*sword, SWING_TIME);
        blade.swung = 0.0;
    }
    if keys.just_pressed(KeyCode::Space) && player.dodging <= 0.0 {
        player.dodging = DODGE_TIME as f32;
        for child in children.iter() {
            combat.make_invulnerable(child, DODGE_TIME);
        }
    }
    if let Some(way) = shot {
        let arrow = arrow(*entity, Team::Heroes, at, way * 900.0, 2);
        commands.spawn((arrow, arrow_picture(meshes, materials, palette::PLAYER)));
    }
}

fn arrow(
    shooter: Entity,
    team: Team,
    from: &Transform,
    velocity: Vec2,
    pierce: u32,
) -> impl Bundle {
    (
        Hitbox::new(Blow {
            weapon: "arrow",
            damage: 20.0,
        })
        .team(team)
        .by(shooter),
        Projectile::new_2d(velocity).pierce(pierce),
        Collider::rectangle(26.0, 6.0),
        CollisionLayers::new(Layer::Hitbox, [Layer::Hurtbox, Layer::Wall]),
        TransformInterpolation,
        Transform::from_translation(from.translation.with_z(2.0))
            .with_rotation(Quat::from_rotation_z(velocity.to_angle())),
    )
}

fn arrow_picture(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    color: Color,
) -> impl Bundle {
    (
        Mesh2d(meshes.add(Rectangle::new(26.0, 4.0))),
        MeshMaterial2d(materials.add(color)),
    )
}

fn patrol(mut walkers: Query<(&Patrol, &Transform, &mut LinearVelocity)>) {
    for (Patrol(low, high), at, mut velocity) in &mut walkers {
        let y = at.translation.y;
        if (y < *low && velocity.y < 0.0) || (y > *high && velocity.y > 0.0) {
            velocity.y = -velocity.y;
        }
    }
}

fn shoot_back(
    mut commands: Commands,
    time: Res<Time>,
    mut archer: Single<(Entity, &mut Archer, &Transform)>,
    player: Single<&Transform, With<Player>>,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<ColorMaterial>>,
) {
    let (entity, archer, at) = &mut *archer;
    if archer.0.tick(time.delta()).just_finished() {
        let aim = (player.translation - at.translation)
            .xy()
            .normalize_or_zero();
        let arrow = arrow(*entity, Team::Monsters, at, aim * 420.0, 1);
        commands.spawn((arrow, arrow_picture(meshes, materials, palette::ENEMY)));
    }
}

fn react(
    mut commands: Commands,
    mut messages: MessageReader<CombatMessage>,
    names: Query<&Name>,
    mut fighters: Query<&mut Fighter>,
    mut log: ResMut<Log>,
) {
    for message in messages.read() {
        match message {
            CombatMessage::Hit(hit) => {
                let Ok(mut target) = fighters.get_mut(hit.target) else {
                    continue;
                };
                let Blow { weapon, damage } = hit.payload;
                let who = names.get(hit.source).map_or("Nobody", Name::as_str);
                let whose = if who.eq_ignore_ascii_case(weapon) {
                    who.to_owned()
                } else {
                    format!("{who}, {weapon}")
                };
                log.add(format!("{whose}: {} -{damage}", target.name));
                target.flash = 0.12;
                target.life -= damage;
                commands.spawn((
                    Number(0.0),
                    Text2d::new(format!("{damage}")),
                    TextFont::from_font_size(20.0),
                    TextColor(palette::ACCENT),
                    Transform::from_translation(hit.at.with_z(5.0)),
                ));
            }
            CombatMessage::Blocked { payload, by, .. } => {
                let by = names.get(*by).map_or("the wall", Name::as_str);
                log.add(format!("an {} hits {by}", payload.weapon));
            }
            _ => {}
        }
    }
}

/// Apart from `react`, because `CombatMut` writes the messages that `react` reads.
fn get_up(
    mut fighters: Query<(&mut Fighter, &Children)>,
    mut combat: CombatMut,
    mut log: ResMut<Log>,
) {
    for (mut fighter, children) in &mut fighters {
        if fighter.life <= 0.0 {
            log.add(format!("{} falls and gets up", fighter.name));
            fighter.life = FULL_LIFE;
            for child in children {
                combat.make_invulnerable(*child, 1.5);
            }
        }
    }
}

/// White when hit, and blinking while nothing can hit it.
fn show_fighters(
    time: Res<Time>,
    mut gizmos: Gizmos,
    mut fighters: Query<(
        &mut Fighter,
        &Children,
        &Transform,
        &MeshMaterial2d<ColorMaterial>,
    )>,
    hurtboxes: Query<&Hurtbox>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    for (mut fighter, children, at, material) in &mut fighters {
        fighter.flash -= time.delta_secs();
        let invulnerable = hurtboxes
            .iter_many(children)
            .matched()
            .any(Hurtbox::is_invulnerable);
        let blink = invulnerable && time.elapsed_secs() % 0.12 < 0.06;
        if let Some(mut material) = materials.get_mut(&material.0) {
            let color = if fighter.flash > 0.0 {
                Color::WHITE
            } else {
                fighter.color.with_alpha(if blink { 0.15 } else { 1.0 })
            };
            // All of it, because a new color alone would stay opaque.
            *material = color.into();
        }

        let left = at.translation.xy() + Vec2::new(-22.0, 34.0);
        gizmos.line_2d(left, left + Vec2::X * 44.0, palette::SURFACE);
        let life = 44.0 * fighter.life / FULL_LIFE;
        gizmos.line_2d(left, left + Vec2::X * life, fighter.color);
    }
}

fn show_blade(time: Res<Time>, mut blade: Single<(&mut Blade, &mut Transform, &mut Visibility)>) {
    let (blade, transform, visibility) = &mut *blade;
    blade.swung += time.delta_secs() / SWING_TIME as f32;
    **visibility = if blade.swung < 1.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let angle = 0.9 - 1.8 * blade.swung.min(1.0);
    transform.rotation = Quat::from_rotation_z(angle);
    transform.translation = transform.rotation * Vec3::X * 53.0;
}

fn show_numbers(
    mut commands: Commands,
    time: Res<Time>,
    mut numbers: Query<(Entity, &mut Number, &mut Transform)>,
) {
    for (entity, mut number, mut transform) in &mut numbers {
        number.0 += time.delta_secs();
        transform.translation.y += 40.0 * time.delta_secs();
        if number.0 > 0.7 {
            commands.entity(entity).despawn();
        }
    }
}

/// What the crate sees: a dark ring for a hurtbox, and yellow for a hitbox while it is on.
fn draw_boxes(
    mut gizmos: Gizmos,
    boxes: Query<(&Collider, &GlobalTransform, Option<&Hitbox>, Has<Hurtbox>)>,
) {
    for (collider, at, hitbox, is_hurtbox) in &boxes {
        let color = match hitbox {
            Some(hitbox) if hitbox.is_active() => palette::ACCENT,
            Some(_) => palette::SURFACE,
            None if is_hurtbox => palette::BACKGROUND,
            None => continue,
        };
        let at = Isometry2d::new(
            at.translation().xy(),
            Rot2::radians(at.rotation().to_euler(EulerRot::ZYX).0),
        );
        let shape = collider.shape_scaled();
        if let Some(ball) = shape.as_ball() {
            gizmos.circle_2d(at, ball.radius, color);
        }
        if let Some(cuboid) = shape.as_cuboid() {
            let half = Vec2::new(cuboid.half_extents.x, cuboid.half_extents.y);
            gizmos.rect_2d(at, 2.0 * half, color);
        }
    }
}

fn read_out(player: Single<&Fighter, With<Player>>, mut readout: ResMut<Readout>) {
    readout.0 = format!("Life {:.0}", player.life);
}
