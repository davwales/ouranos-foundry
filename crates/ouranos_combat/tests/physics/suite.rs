//! The same tests for both dimensions. The file that includes this one says which.
#![allow(clippy::unwrap_used)]

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;
use bevy_math::{Quat, Vec3};
use bevy_time::{Time, TimePlugin, TimeUpdateStrategy};
use bevy_transform::prelude::*;
use ouranos_combat::CombatMessage::{Blocked, Expired, Hit};
use ouranos_combat::Projectile;

use crate::avian::prelude::*;
use crate::{ball, plugin, slab, velocity};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Team {
    Red,
}

type Hitbox = ouranos_combat::Hitbox<&'static str, Team>;
type Hurtbox = ouranos_combat::Hurtbox<Team>;
type CombatMut<'w, 's> = ouranos_combat::CombatMut<'w, 's, &'static str, Team>;
type CombatMessage = ouranos_combat::CombatMessage<&'static str>;

/// How many units per second is one unit per step.
const STEPS: f32 = 64.0;

#[derive(Resource, Default)]
struct Seen(Vec<CombatMessage>);

struct World {
    app: App,
}

impl World {
    /// Every frame is one step of 1/64 second. There is no gravity.
    fn new() -> Self {
        Self::with(|_| {})
    }

    /// `first` adds systems ahead of the plugins', so that only what they say about order puts
    /// them after it.
    fn with(first: impl FnOnce(&mut App)) -> Self {
        let mut app = App::new();
        first(&mut app);
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            TransformPlugin,
            PhysicsPlugins::default(),
            plugin(),
        ))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .insert_resource(Gravity::ZERO)
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut messages: MessageReader<CombatMessage>, mut seen: ResMut<Seen>| {
                seen.0.extend(messages.read().cloned());
            },
        );
        app.finish();
        app.cleanup();
        app.update();
        Self { app }
    }

    fn spawn(&mut self, bundle: impl Bundle) -> Entity {
        self.app.world_mut().spawn(bundle).id()
    }

    /// Someone to hit, 4 wide.
    fn target(&mut self, x: f32) -> Entity {
        self.spawn((Hurtbox::default(), slab(4.0), Sensor, at(x)))
    }

    /// 4 wide as well.
    fn wall(&mut self, x: f32) -> Entity {
        self.spawn((RigidBody::Static, slab(4.0), at(x)))
    }

    /// A shot from the origin with a radius of 1, along X.
    fn shoot(&mut self, projectile: Projectile) -> Entity {
        self.spawn((arrow(), projectile, at(0.0)))
    }

    fn swing(&mut self, hitbox: Entity, seconds: f64) {
        self.app
            .world_mut()
            .run_system_once(move |mut combat: CombatMut| {
                assert!(combat.swing(hitbox, seconds));
            })
            .unwrap();
    }

    fn step(&mut self, times: u32) {
        for _ in 0..times {
            self.app.update();
        }
    }

    fn move_to(&mut self, entity: Entity, x: f32) {
        self.app
            .world_mut()
            .get_mut::<Transform>(entity)
            .unwrap()
            .translation
            .x = x;
    }

    fn exists(&self, entity: Entity) -> bool {
        self.app.world().get_entity(entity).is_ok()
    }

    /// Where it is, if it still is.
    fn x(&self, entity: Entity) -> Option<f32> {
        let transform = self.app.world().get::<Transform>(entity)?;
        Some(transform.translation.x)
    }

    /// What was announced since the last call.
    fn seen(&mut self) -> Vec<CombatMessage> {
        std::mem::take(&mut self.app.world_mut().resource_mut::<Seen>().0)
    }

    /// What was hit since the last call.
    fn hits(&mut self) -> Vec<Entity> {
        self.seen()
            .into_iter()
            .filter_map(|message| match message {
                Hit(hit) => Some(hit.hurtbox),
                _ => None,
            })
            .collect()
    }

    /// What was hit since the last call, and then what blocked the shot.
    fn hits_and_wall(&mut self) -> (Vec<Entity>, Option<Entity>) {
        let mut hits = Vec::new();
        let mut wall = None;
        for message in self.seen() {
            assert_eq!(wall, None, "nothing comes after the wall");
            match message {
                Hit(hit) => hits.push(hit.hurtbox),
                Blocked { by, .. } => wall = Some(by),
                _ => {}
            }
        }
        (hits, wall)
    }
}

fn at(x: f32) -> Transform {
    Transform::from_xyz(x, 0.0, 0.0)
}

fn blow() -> Hitbox {
    Hitbox::new("blow")
}

fn arrow() -> impl Bundle {
    (blow(), ball(1.0))
}

/// Flies this far along X in a step.
fn flying(distance: f32) -> Projectile {
    Projectile::new_3d(Vec3::X * distance * STEPS)
}

// Overlaps

#[test]
fn a_swing_hits_what_it_already_overlaps_and_only_that() {
    let mut world = World::new();
    let sword = world.spawn((blow().inactive(), ball(5.0), Sensor, at(0.0)));
    let near = world.target(6.0);
    world.target(8.0);
    world.step(3);
    assert_eq!(world.hits(), []);

    world.swing(sword, 1.0);
    world.step(1);
    let seen = world.seen();
    assert!(
        matches!(&seen[..], [Hit(hit)] if hit.hurtbox == near && (hit.at - Vec3::X * 4.0).length() < 0.001),
        "{seen:?}"
    );
    world.step(3);
    assert_eq!(world.hits(), []);
}

#[test]
fn a_swing_that_is_shorter_than_a_step_still_hits() {
    let mut world = World::new();
    let sword = world.spawn((blow().inactive(), ball(5.0), Sensor, at(0.0)));
    let near = world.target(0.0);
    world.step(2);
    world.swing(sword, 0.0);
    world.step(2);
    assert_eq!(world.hits(), [near]);
}

#[test]
fn a_hitbox_that_is_turned_and_swung_hits_where_it_is_now() {
    let mut world = World::new();
    let knight = world.spawn(at(0.0));
    let sword = world.spawn((
        blow().inactive(),
        ball(5.0),
        Sensor,
        at(50.0),
        ChildOf(knight),
    ));
    let behind = world.target(-50.0);
    world.target(50.0);
    world.step(3);

    let mut transform = world.app.world_mut().get_mut::<Transform>(knight).unwrap();
    transform.rotation = Quat::from_rotation_z(std::f32::consts::PI);
    world.swing(sword, 0.0);
    world.step(1);
    assert_eq!(world.hits(), [behind]);
}

#[test]
fn a_target_that_is_moved_is_hit_where_it_is_now() {
    let mut world = World::new();
    world.spawn((blow(), ball(5.0), Sensor, at(0.0)));
    let far = world.target(500.0);
    world.step(3);
    assert_eq!(world.hits(), []);
    world.move_to(far, 0.0);
    world.step(1);
    assert_eq!(world.hits(), [far]);
}

#[test]
fn a_child_is_where_its_body_is() {
    // All of them fly 10 a step, side by side. One step apart, they would not touch.
    let mut world = World::new();
    let body = || (RigidBody::Kinematic, velocity(640.0), at(0.0));
    let shape = || (ball(2.0), Sensor);
    let [knight, ghost] = [(); 2].map(|()| world.spawn(body()));
    let sword = world.spawn((blow().inactive(), shape(), ChildOf(knight)));
    let charge = world.spawn((blow().inactive(), shape(), body()));
    let mut hurtboxes = [
        world.spawn((Hurtbox::default(), shape(), ChildOf(ghost))),
        world.spawn((Hurtbox::default(), shape(), body())),
    ];
    hurtboxes.sort();

    world.step(5);
    for hitbox in [sword, charge] {
        world.swing(hitbox, 0.0);
        world.step(1);
        assert_eq!(world.hits(), hurtboxes);
    }
}

#[test]
fn a_hitbox_finds_only_the_layers_it_filters_for() {
    let mut world = World::new();
    let layers = |member: u32, filter: u32| CollisionLayers::new(member, filter);
    world.spawn((blow(), ball(5.0), Sensor, layers(1, 2), at(0.0)));
    world.target(0.0);
    let hurtbox = (Hurtbox::default(), ball(1.0), Sensor);
    // It needs no filter of its own.
    let found = world.spawn((hurtbox, layers(2, 0), at(0.0)));
    world.step(1);
    assert_eq!(world.hits(), [found]);
}

#[test]
fn damage_lands_in_the_order_of_the_entities() {
    let mut world = World::new();
    let mut spikes = [(); 3].map(|()| world.spawn((blow(), ball(5.0), Sensor, at(0.0))));
    let mut targets = [3.0, 0.0, -3.0].map(|x| world.target(x));
    spikes.sort();
    targets.sort();
    // Moves some to another archetype, and so to another place in every query.
    for entity in [spikes[0], targets[1]] {
        let mut entity = world.app.world_mut().entity_mut(entity);
        entity.insert(Name::new("moved"));
    }
    world.step(1);
    let seen: Vec<_> = world
        .seen()
        .into_iter()
        .map(|message| match message {
            Hit(hit) => (hit.hitbox, hit.hurtbox),
            other => panic!("{other:?}"),
        })
        .collect();
    let expected: Vec<_> = spikes
        .into_iter()
        .flat_map(|spike| targets.map(|target| (spike, target)))
        .collect();
    assert_eq!(seen, expected);
}

#[test]
fn swings_land_before_projectiles() {
    // Whichever is spawned first, and so comes first as an entity.
    for swing_first in [true, false] {
        let mut world = World::new();
        let spikes = (blow(), ball(5.0), Sensor, at(0.0));
        let mut hitboxes = Vec::new();
        if swing_first {
            hitboxes.push(world.spawn(spikes));
            hitboxes.push(world.shoot(flying(1.0)));
        } else {
            hitboxes.push(world.shoot(flying(1.0)));
            hitboxes.insert(0, world.spawn(spikes));
        }
        world.target(0.0);
        world.step(1);
        let seen = world.seen();
        assert!(
            matches!(&seen[..], [Hit(one), Hit(two)] if [one.hitbox, two.hitbox] == hitboxes[..]),
            "{seen:?}"
        );
    }
}

#[test]
fn whoever_stands_in_spikes_is_hit_every_so_often() {
    let mut world = World::new();
    world.spawn((blow().rehit_every(0.5), ball(5.0), Sensor, at(0.0)));
    let target = world.target(0.0);
    world.step(32);
    assert_eq!(world.hits(), [target]);
    world.step(1);
    assert_eq!(world.hits(), [target]);
}

#[test]
fn what_has_no_collider_or_a_disabled_one_neither_hits_nor_is_hit() {
    let mut world = World::new();
    world.spawn((blow(), at(0.0)));
    world.spawn((blow(), ball(5.0), Sensor, ColliderDisabled, at(0.0)));
    world.target(0.0);
    world.spawn((blow(), ball(5.0), Sensor, at(100.0)));
    world.spawn((Hurtbox::default(), at(100.0)));
    world.spawn((Hurtbox::default(), ball(5.0), ColliderDisabled, at(100.0)));
    let arrow = world.spawn((blow(), flying(1.0), at(50.0)));
    world.step(3);
    assert_eq!(world.seen(), []);
    assert_eq!(world.x(arrow), Some(50.0));
}

#[test]
fn what_is_despawned_between_two_steps_is_no_longer_there() {
    let mut world = World::new();
    let spikes = world.spawn((blow().rehit_every(0.0), ball(5.0), Sensor, at(0.0)));
    let [one, two] = [(); 2].map(|()| world.target(0.0));
    world.step(1);
    assert_eq!(world.hits().len(), 2);
    world.app.world_mut().despawn(one);
    world.step(1);
    assert_eq!(world.hits(), [two]);
    world.app.world_mut().despawn(spikes);
    world.step(1);
    assert_eq!(world.hits(), []);
}

#[test]
fn nothing_happens_while_physics_is_paused() {
    let mut world = World::new();
    world.step(2);
    let mut time = world.app.world_mut().resource_mut::<Time<Physics>>();
    time.pause();
    // Avian finishes the step it is in.
    world.step(2);
    let spikes = world.spawn((blow().inactive(), ball(5.0), Sensor, at(0.0)));
    world.target(0.0);
    world.swing(spikes, 0.1);
    let arrow = world.shoot(flying(1.0));
    world.step(20);
    assert_eq!(world.seen(), []);
    assert_eq!(world.x(arrow), Some(0.0));

    world
        .app
        .world_mut()
        .resource_mut::<Time<Physics>>()
        .unpause();
    world.step(1);
    assert_eq!(world.hits().len(), 2);
}

#[test]
fn a_system_after_physics_reads_a_hit_in_the_same_step() {
    #[derive(Resource, Default)]
    struct Now(Vec<Entity>);

    let mut world = World::with(|app| {
        app.init_resource::<Now>().add_systems(
            FixedPostUpdate,
            (|mut messages: MessageReader<CombatMessage>, mut now: ResMut<Now>| {
                now.0.clear();
                now.0
                    .extend(messages.read().filter_map(|message| match message {
                        Hit(hit) => Some(hit.hurtbox),
                        _ => None,
                    }));
            })
            .after(PhysicsSystems::StepSimulation),
        );
    });
    world.spawn((blow(), ball(5.0), Sensor, at(0.0)));
    let target = world.target(0.0);
    world.step(1);
    assert_eq!(world.app.world().resource::<Now>().0, [target]);
}

// Projectiles

#[test]
fn a_projectile_moves_by_its_velocity_with_or_without_a_body() {
    let mut world = World::new();
    let plain = world.shoot(flying(3.0));
    let body = world.shoot(flying(3.0));
    world
        .app
        .world_mut()
        .entity_mut(body)
        .insert(RigidBody::Kinematic);
    for arrow in [plain, body] {
        world.move_to(arrow, -1.0);
    }
    world.step(1);
    assert_eq!([world.x(plain), world.x(body)], [Some(2.0); 2]);
    world.step(4);
    assert_eq!([world.x(plain), world.x(body)], [Some(14.0); 2]);

    // Moved by the game in between.
    for arrow in [plain, body] {
        world.move_to(arrow, 50.0);
    }
    world.step(1);
    assert_eq!([world.x(plain), world.x(body)], [Some(53.0); 2]);
}

#[test]
fn a_projectile_flies_through_the_world_and_not_through_its_parent() {
    let mut world = World::new();
    let turned = Transform::from_xyz(100.0, 0.0, 0.0)
        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    let level = world.spawn(turned);
    let target = world.target(105.0);
    let arrow = world.shoot(flying(1.0));
    world
        .app
        .world_mut()
        .entity_mut(arrow)
        .insert(ChildOf(level));
    world.step(2);
    let transform = world.app.world().get::<Transform>(arrow).unwrap();
    assert!((transform.translation - Vec3::NEG_Y * 2.0).length() < 0.001);
    world.step(1);
    assert_eq!(world.hits(), [target]);
}

#[test]
fn however_fast_it_hits_a_thin_target() {
    // Whichever is spawned first.
    for target_first in [true, false] {
        let mut world = World::new();
        let early = target_first.then(|| world.target(300.0));
        let arrow = world.shoot(flying(1000.0));
        let target = early.unwrap_or_else(|| world.target(300.0));
        world.step(1);
        let seen = world.seen();
        assert!(
            matches!(&seen[..], [Hit(hit)] if hit.hurtbox == target && hit.hitbox == arrow && (hit.at.x - 298.0).abs() < 0.01),
            "{seen:?}"
        );
        assert!(!world.exists(arrow));
    }
}

#[test]
fn it_hits_in_the_order_it_reaches_and_stops_when_it_is_used_up() {
    let mut world = World::new();
    let far = world.target(300.0);
    let near = world.target(100.0);
    let middle = world.target(200.0);
    let arrow = world.shoot(flying(1000.0).pierce(2));
    world.step(1);
    assert_eq!(world.hits(), [near, middle]);
    assert!(!world.exists(arrow));

    let arrow = world.shoot(flying(1000.0).pierce(4));
    world.step(3);
    assert_eq!(world.hits(), [near, middle, far]);
    assert_eq!(world.x(arrow), Some(3000.0));
}

#[test]
fn in_a_crowd_it_finds_all_that_is_in_its_way_and_nothing_else() {
    let mut world = World::new();
    let mut in_the_way = Vec::new();
    // Far ones first, and some with a body: Avian keeps those apart from the others.
    for i in (0..400).rev() {
        let (column, row) = (i % 20 + 1, i / 20 + 1);
        let place = Transform::from_xyz(column as f32 * 10.0, row as f32 * 10.0, 0.0);
        let target = world.spawn((Hurtbox::default(), ball(1.0), Sensor, place));
        if i % 3 == 0 {
            world
                .app
                .world_mut()
                .entity_mut(target)
                .insert(RigidBody::Static);
        }
        if column == row {
            in_the_way.insert(0, target);
        }
    }
    let diagonal = Projectile::new_3d(Vec3::new(1.0, 1.0, 0.0) * 300.0 * STEPS);
    world.shoot(diagonal.pierce(100));
    world.step(1);
    assert_eq!(world.hits(), in_the_way);
}

#[test]
fn a_slow_one_pierces_each_target_once() {
    let mut world = World::new();
    let target = world.target(10.0);
    world.shoot(flying(0.5).pierce(3));
    world.step(60);
    assert_eq!(world.hits(), [target]);
}

#[test]
fn a_wall_stops_it_and_spares_what_is_behind() {
    let mut world = World::new();
    let before = world.target(100.0);
    let wall = world.wall(200.0);
    world.target(300.0);
    let arrow = world.shoot(flying(1000.0).pierce(9));
    world.step(1);
    assert!(!world.exists(arrow));
    let seen = world.seen();
    assert!(
        matches!(&seen[..], [Hit(hit), Blocked { by, at, .. }]
            if hit.hurtbox == before && *by == wall && (at.x - 198.0).abs() < 0.01),
        "{seen:?}"
    );
}

#[test]
fn a_step_that_ends_flush_with_a_wall_is_as_good_as_one_that_ends_in_it() {
    // The nose is 1 ahead, so the eighth step ends exactly at the face of the wall, at 9.
    let mut world = World::new();
    let wall = world.wall(11.0);
    world.target(14.0);
    world.shoot(flying(1.0));
    world.step(20);
    assert_eq!(world.hits_and_wall(), (vec![], Some(wall)));
}

#[test]
fn inside_a_wall_it_tries_what_it_overlaps_and_is_blocked_where_it_is() {
    for wall_first in [true, false] {
        let mut world = World::new();
        let early = wall_first.then(|| world.wall(0.0));
        let pressed_against_it = world.target(2.0);
        let wall = early.unwrap_or_else(|| world.wall(0.0));
        world.target(20.0);
        let arrow = world.shoot(flying(100.0).pierce(9));
        world.step(1);
        assert_eq!(
            world.hits_and_wall(),
            (vec![pressed_against_it], Some(wall))
        );
        assert!(!world.exists(arrow));
    }
}

#[test]
fn neither_the_shooter_nor_a_sensor_nor_another_shot_is_in_the_way() {
    let mut world = World::new();
    let shooter = world.spawn((RigidBody::Static, Hurtbox::default(), slab(4.0), at(0.0)));
    world.spawn((slab(2.0), ChildOf(shooter), at(5.0)));
    world.spawn((slab(4.0), Sensor, at(20.0)));
    world.shoot(flying(0.0));
    let arrow = world.spawn((blow().by(shooter), ball(1.0), flying(100.0), at(-10.0)));
    world.step(1);
    assert_eq!(world.x(arrow), Some(90.0));
}

#[test]
fn it_flies_through_what_it_does_not_filter_for() {
    let mut world = World::new();
    world.wall(20.0);
    world.target(30.0);
    let arrow = world.shoot(flying(100.0));
    let layers = CollisionLayers::new(LayerMask(1), LayerMask(2));
    world.app.world_mut().entity_mut(arrow).insert(layers);
    world.step(1);
    assert_eq!(world.x(arrow), Some(100.0));
}

#[test]
fn a_body_stops_a_shot_at_its_hurtbox_unless_the_shot_leaves_out_its_layer() {
    for (filter, reaches) in [(0b111, false), (0b110, true)] {
        let mut world = World::new();
        let enemy = world.spawn((RigidBody::Static, slab(20.0), at(50.0)));
        let heart = world.spawn((
            Hurtbox::default(),
            ball(3.0),
            Sensor,
            CollisionLayers::new(0b010, 0),
            ChildOf(enemy),
        ));
        let arrow = world.shoot(flying(100.0));
        let layers = CollisionLayers::new(LayerMask(1), LayerMask(filter));
        world.app.world_mut().entity_mut(arrow).insert(layers);
        world.step(1);
        let expected = if reaches {
            (vec![heart], None)
        } else {
            (vec![], Some(enemy))
        };
        assert_eq!(world.hits_and_wall(), expected);
    }
}

#[test]
fn a_body_that_is_its_own_hurtbox_is_hit_and_is_no_wall() {
    let mut world = World::new();
    world.spawn((
        RigidBody::Static,
        Hurtbox::default().team(Team::Red),
        slab(4.0),
        at(10.0),
    ));
    let enemy = world.spawn((RigidBody::Static, Hurtbox::default(), slab(4.0), at(20.0)));
    let arrow = world.spawn((
        blow().team(Team::Red),
        ball(1.0),
        flying(100.0).pierce(2),
        at(0.0),
    ));
    world.step(1);
    assert_eq!(world.hits(), [enemy]);
    assert_eq!(world.x(arrow), Some(100.0));
}

#[test]
fn it_never_reaches_past_its_range() {
    let mut world = World::new();
    world.target(260.0);
    let arrow = world.shoot(flying(100.0).range(250.0));
    world.step(3);
    assert!(!world.exists(arrow));
    let seen = world.seen();
    assert!(
        matches!(&seen[..], [Expired { at, .. }] if (*at - Vec3::X * 250.0).length() < 0.001),
        "{seen:?}"
    );
}

#[test]
fn one_that_stands_still_waits_for_somebody() {
    let mut world = World::new();
    let mine = world.shoot(flying(0.0));
    let target = world.target(50.0);
    world.step(5);
    assert_eq!(world.seen(), []);
    world.move_to(target, 2.0);
    world.step(1);
    assert_eq!(world.hits(), [target]);
    assert!(!world.exists(mine));
}

#[test]
fn it_goes_where_its_velocity_says_now() {
    let mut world = World::new();
    let arrow = world.shoot(flying(1.0));
    world.step(1);
    let mut projectile = world.app.world_mut().get_mut::<Projectile>(arrow).unwrap();
    projectile.velocity = Vec3::Y * STEPS;
    world.step(2);
    let transform = world.app.world().get::<Transform>(arrow).unwrap();
    assert_eq!(transform.translation, Vec3::new(1.0, 2.0, 0.0));
}

#[test]
fn it_flies_on_when_its_shooter_is_gone() {
    let mut world = World::new();
    let shooter = world.spawn(at(0.0));
    world.spawn((blow().by(shooter), ball(1.0), flying(10.0), at(0.0)));
    let target = world.target(50.0);
    world.step(1);
    world.app.world_mut().despawn(shooter);
    world.step(5);
    let seen = world.seen();
    assert!(
        matches!(&seen[..], [Hit(hit)] if hit.source == shooter && hit.target == target),
        "{seen:?}"
    );
}
