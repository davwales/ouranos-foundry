//! Who hits whom, how often, invulnerability and flight, without any physics.
#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;
use bevy_math::{Vec2, Vec3};
use bevy_time::{Fixed, Time, TimePlugin, TimeUpdateStrategy};
use ouranos_combat::CombatMessage::{
    Blocked, Expired, Hit, InvulnerabilityEnded, InvulnerabilityStarted,
};
use ouranos_combat::{CombatPlugin, CombatRoot, Contact, Projectile};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Team {
    Red,
    Blue,
}

type Hitbox = ouranos_combat::Hitbox<&'static str, Team>;
type Hurtbox = ouranos_combat::Hurtbox<Team>;
type CombatMut<'w, 's> = ouranos_combat::CombatMut<'w, 's, &'static str, Team>;
type CombatMessage = ouranos_combat::CombatMessage<&'static str>;

const AT: Vec3 = Vec3::new(1.0, 2.0, 3.0);

#[derive(Resource, Default)]
struct Seen(Vec<CombatMessage>);

struct World {
    app: App,
}

impl World {
    /// Steps of a hundredth of a second, which don't add up to a tenth in floating point.
    fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            TimePlugin,
            CombatPlugin::<&'static str, Team>::without_physics(FixedUpdate),
        ))
        .insert_resource(Time::<Fixed>::from_duration(Duration::from_millis(10)))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut messages: MessageReader<CombatMessage>, mut seen: ResMut<Seen>| {
                seen.0.extend(messages.read().cloned());
            },
        );
        app.update();
        Self { app }
    }

    fn spawn(&mut self, bundle: impl Bundle) -> Entity {
        self.app.world_mut().spawn(bundle).id()
    }

    fn act<R: 'static>(&mut self, act: impl Fn(&mut CombatMut) -> R + Send + Sync + 'static) -> R {
        self.app
            .world_mut()
            .run_system_once(move |mut combat: CombatMut| act(&mut combat))
            .unwrap()
    }

    fn touch(&mut self, hitbox: Entity, hurtbox: Entity) -> bool {
        self.act(move |combat| combat.touch(hitbox, hurtbox, AT))
    }

    fn hit(&mut self, hitbox: Entity, hurtbox: Entity) -> bool {
        self.act(move |combat| combat.hit(hitbox, hurtbox, AT))
    }

    /// Touches in every step, as something that stays inside does. The steps on which it landed.
    fn hits_on(&mut self, steps: u32, hitbox: Entity, hurtbox: Entity) -> Vec<u32> {
        (0..steps)
            .filter(|_| {
                let landed = self.touch(hitbox, hurtbox);
                self.app.update();
                landed
            })
            .collect()
    }

    fn step(&mut self, times: u32) {
        for _ in 0..times {
            self.app.update();
        }
    }

    fn fly(&mut self, projectile: Entity, seconds: f64, contacts: &[Contact]) -> Vec3 {
        let contacts = contacts.to_vec();
        self.act(move |combat| combat.fly(projectile, Vec3::ZERO, seconds, |_| contacts.clone()))
    }

    fn is_active(&self, hitbox: Entity) -> bool {
        self.app.world().get::<Hitbox>(hitbox).unwrap().is_active()
    }

    fn is_invulnerable(&self, hurtbox: Entity) -> bool {
        let hurtbox = self.app.world().get::<Hurtbox>(hurtbox).unwrap();
        hurtbox.is_invulnerable()
    }

    fn exists(&self, entity: Entity) -> bool {
        self.app.world().get_entity(entity).is_ok()
    }

    /// What was announced since the last call.
    fn seen(&mut self) -> Vec<CombatMessage> {
        self.app.update();
        std::mem::take(&mut self.app.world_mut().resource_mut::<Seen>().0)
    }

    /// Who hit whom since the last call.
    fn seen_hits(&mut self) -> Vec<(Entity, Entity)> {
        self.seen()
            .into_iter()
            .filter_map(|message| match message {
                Hit(hit) => Some((hit.source, hit.target)),
                _ => None,
            })
            .collect()
    }
}

fn hitbox() -> Hitbox {
    Hitbox::new("blow")
}

fn hurtbox() -> Hurtbox {
    Hurtbox::default()
}

fn wall(entity: Entity, distance: f32) -> Contact {
    Contact {
        entity,
        distance,
        at: AT,
        solid: true,
    }
}

fn target(entity: Entity, distance: f32) -> Contact {
    Contact {
        solid: false,
        ..wall(entity, distance)
    }
}

// Who hits whom

#[test]
fn different_teams_hit_each_other_and_no_team_hits_everyone() {
    use Team::{Blue, Red};
    for (attacker, victim, lands) in [
        (Some(Red), Some(Blue), true),
        (Some(Red), Some(Red), false),
        (None, Some(Red), true),
        (Some(Red), None, true),
        (None, None, true),
    ] {
        let mut world = World::new();
        let mut sword = hitbox();
        sword.team = attacker;
        let mut body = hurtbox();
        body.team = victim;
        let (sword, body) = (world.spawn(sword), world.spawn(body));
        assert_eq!(world.touch(sword, body), lands, "{attacker:?} {victim:?}");
        assert_eq!(world.hit(sword, body), lands, "{attacker:?} {victim:?}");
        let expected = if lands {
            vec![(sword, body); 2]
        } else {
            vec![]
        };
        assert_eq!(world.seen_hits(), expected);
    }
}

#[test]
fn a_hit_says_everything_about_itself() {
    let mut world = World::new();
    let knight = world.spawn(());
    let arm = world.spawn(ChildOf(knight));
    let sword = world.spawn((hitbox(), ChildOf(arm)));
    let ghost = world.spawn(());
    let body = world.spawn((hurtbox(), ChildOf(ghost)));
    assert!(world.touch(sword, body));
    assert_eq!(
        world.seen(),
        [Hit(ouranos_combat::Hit {
            hitbox: sword,
            source: knight,
            hurtbox: body,
            target: ghost,
            payload: "blow",
            at: AT,
        })]
    );
}

#[test]
fn who_is_named_comes_before_who_is_above() {
    let mut world = World::new();
    let [level, archer, ghost] = [(); 3].map(|()| world.spawn(()));
    let arrow = world.spawn((hitbox().by(archer), ChildOf(level)));
    let body = world.spawn((hurtbox().of(ghost), ChildOf(level)));
    assert!(world.touch(arrow, body));
    assert_eq!(world.seen_hits(), [(archer, ghost)]);
}

#[test]
fn in_a_level_the_marked_ones_are_told_apart() {
    let mut world = World::new();
    let level = world.spawn(());
    let mut character = |team| {
        let root = world.spawn((CombatRoot, ChildOf(level)));
        let arm = world.spawn(ChildOf(root));
        let sword = world.spawn((hitbox().team(team), ChildOf(arm)));
        let body = world.spawn((hurtbox().team(team), ChildOf(root)));
        (root, sword, body)
    };
    let (knight, sword, own_body) = character(Team::Red);
    let (ghost, _, body) = character(Team::Blue);
    let barrel = world.spawn((CombatRoot, hurtbox(), ChildOf(level)));

    assert!(!world.touch(sword, own_body));
    assert!(world.touch(sword, body));
    assert!(world.touch(sword, barrel));
    assert_eq!(world.seen_hits(), [(knight, ghost), (knight, barrel)]);
}

#[test]
fn unmarked_characters_in_a_level_are_warned_about_once() {
    thread_local!(static WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });
    struct Logger;
    impl log::Log for Logger {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            WARNINGS.with_borrow_mut(|warnings| warnings.push(record.args().to_string()));
        }
        fn flush(&self) {}
    }
    log::set_logger(&Logger).unwrap();
    log::set_max_level(log::LevelFilter::Warn);

    let mut world = World::new();
    let level = world.spawn(());
    let sword = world.spawn((hitbox().team(Team::Red), ChildOf(level)));
    let own_body = world.spawn((hurtbox().team(Team::Red), ChildOf(level)));
    let body = world.spawn((hurtbox().team(Team::Blue), ChildOf(level)));
    let touch = move |hurtbox| {
        move |combat: &mut CombatMut| {
            assert!(!combat.touch(sword, hurtbox, AT));
            assert!(!combat.touch(sword, hurtbox, AT));
        }
    };
    world.act(touch(own_body));
    assert!(WARNINGS.with_borrow(Vec::is_empty));
    world.act(touch(body));
    WARNINGS.with_borrow(|warnings| {
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("CombatRoot"), "{warnings:?}");
    });
}

#[test]
fn a_shot_from_the_hand_of_a_marked_one_spares_their_body() {
    let mut world = World::new();
    let level = world.spawn(());
    let archer = world.spawn((CombatRoot, ChildOf(level)));
    let body = world.spawn(ChildOf(archer));
    let door = world.spawn(ChildOf(level));
    let arrow = world.spawn((hitbox(), Projectile::new_2d(Vec2::X), ChildOf(archer)));
    world.fly(arrow, 1.0, &[wall(body, 0.1), wall(door, 0.5)]);
    let seen = world.seen();
    assert!(
        matches!(seen[..], [Blocked { by, source, .. }] if by == door && source == archer),
        "{seen:?}"
    );
}

#[test]
fn nobody_hits_themselves() {
    let mut world = World::new();
    // The hurtbox is on the character, or below it, or named as its own.
    let knight = world.spawn(hurtbox());
    let arm = world.spawn(ChildOf(knight));
    let sword = world.spawn((hitbox(), ChildOf(arm)));
    let head = world.spawn((hurtbox(), ChildOf(knight)));
    let shadow = world.spawn(hurtbox().of(knight));
    let arrow = world.spawn(hitbox().by(knight));
    for weapon in [sword, arrow] {
        for own in [knight, head, shadow] {
            assert!(!world.touch(weapon, own));
            assert!(!world.hit(weapon, own));
        }
    }
    // Both on one entity, as a ghost that hurts by touch.
    let ghost = world.spawn((hitbox(), hurtbox()));
    assert!(!world.touch(ghost, ghost));
    assert!(world.touch(ghost, knight));
}

#[test]
fn a_hit_without_physics_needs_no_swing() {
    let mut world = World::new();
    let (gun, body) = (world.spawn(hitbox().inactive()), world.spawn(hurtbox()));
    assert!(!world.touch(gun, body));
    assert!(world.hit(gun, body));
    assert!(world.hit(gun, body));
    assert_eq!(world.seen_hits().len(), 2);
}

// How often

#[test]
fn a_swing_hits_each_target_once() {
    let mut world = World::new();
    let sword = world.spawn(hitbox().inactive());
    let (one, two) = (world.spawn(hurtbox()), world.spawn(hurtbox()));
    assert!(world.act(move |combat| combat.swing(sword, 1.0)));
    assert_eq!(world.hits_on(20, sword, one), [0]);
    assert_eq!(world.hits_on(20, sword, two), [0]);

    // Swung again before the last swing is over.
    world.act(move |combat| combat.swing(sword, 1.0));
    assert_eq!(world.hits_on(20, sword, one), [0]);
}

#[test]
fn a_swing_lasts_the_steps_that_fit_its_time_and_at_least_one() {
    for (seconds, steps) in [
        (0.1, 10),
        (0.15, 15),
        (0.5, 50),
        (0.001, 1),
        (0.0, 1),
        (-1.0, 1),
        (f64::NAN, 1),
    ] {
        let mut world = World::new();
        let sword = world.spawn(hitbox().inactive().rehit_every(0.0));
        let body = world.spawn(hurtbox());
        world.act(move |combat| combat.swing(sword, seconds));
        let hits = world.hits_on(60, sword, body);
        assert_eq!(hits.len(), steps, "{seconds}");
        assert!(!world.is_active(sword));
    }
}

#[test]
fn a_hitbox_is_on_until_it_is_stopped() {
    let mut world = World::new();
    let (spikes, body) = (world.spawn(hitbox()), world.spawn(hurtbox()));
    world.step(1000);
    assert!(world.is_active(spikes));
    assert!(world.act(move |combat| combat.stop(spikes)));
    assert!(!world.touch(spikes, body));

    world.act(move |combat| combat.swing(spikes, f64::INFINITY));
    world.step(1000);
    assert!(world.touch(spikes, body));
}

#[test]
fn whoever_stays_inside_is_hit_again_on_their_own_clock() {
    let mut world = World::new();
    let spikes = world.spawn(hitbox().rehit_every(0.1));
    let (one, two) = (world.spawn(hurtbox()), world.spawn(hurtbox()));
    assert_eq!(world.hits_on(35, spikes, one), [0, 10, 20, 30]);
    assert!(world.touch(spikes, two));
    // `one` was hit on step 30, `two` just now, on step 35.
    let mut later = Vec::new();
    for step in 35..50 {
        for body in [one, two] {
            if world.touch(spikes, body) {
                later.push((step, body));
            }
        }
        world.step(1);
    }
    assert_eq!(later, [(40, one), (45, two)]);
}

// Invulnerability

#[test]
fn a_refused_hit_is_not_recorded_and_lands_when_the_window_ends() {
    let mut world = World::new();
    let (sword, body) = (world.spawn(hitbox()), world.spawn(hurtbox()));
    assert!(world.act(move |combat| combat.make_invulnerable(body, 0.1)));
    assert!(!world.hit(sword, body));
    assert_eq!(world.hits_on(20, sword, body), [10]);
    let seen = world.seen();
    assert!(matches!(
        seen[..],
        [InvulnerabilityStarted { hurtbox: a }, InvulnerabilityEnded { hurtbox: b }, Hit(_)]
            if a == body && b == body
    ));
}

#[test]
fn a_hit_makes_invulnerable_if_the_hurtbox_says_so() {
    let mut world = World::new();
    let [one, two] = [(); 2].map(|()| world.spawn(hitbox().rehit_every(0.0)));
    let body = world.spawn(hurtbox().invulnerable_after_hit(0.1));
    assert!(world.touch(one, body));
    assert!(!world.touch(two, body));
    assert!(world.is_invulnerable(body));
    let seen = world.seen();
    assert!(matches!(seen[..], [Hit(_), InvulnerabilityStarted { hurtbox }] if hurtbox == body));

    // One of the ten steps has passed.
    assert_eq!(world.hits_on(25, two, body), [9, 19]);
}

#[test]
fn a_window_is_never_shortened_and_announced_once() {
    let mut world = World::new();
    let body = world.spawn(hurtbox());
    let protect = |world: &mut World, seconds| {
        world.act(move |combat| combat.make_invulnerable(body, seconds))
    };
    assert!(protect(&mut world, 0.1));
    assert!(!protect(&mut world, 0.05));
    world.step(9);
    assert!(world.is_invulnerable(body));
    assert!(!protect(&mut world, 0.1));
    world.step(9);
    assert!(world.is_invulnerable(body));
    world.step(1);
    assert!(!world.is_invulnerable(body));
    assert_eq!(
        world.seen(),
        [
            InvulnerabilityStarted { hurtbox: body },
            InvulnerabilityEnded { hurtbox: body }
        ]
    );
}

#[test]
fn a_window_without_an_end_waits_to_be_ended() {
    let mut world = World::new();
    let body = world.spawn(hurtbox());
    let end = move |combat: &mut CombatMut| combat.end_invulnerability(body);
    assert!(!world.act(end));
    world.act(move |combat| combat.make_invulnerable(body, f64::INFINITY));
    world.step(1000);
    assert!(world.is_invulnerable(body));
    assert!(world.act(end));
    assert!(!world.act(end));
    world.step(10);
    assert_eq!(
        world.seen(),
        [
            InvulnerabilityStarted { hurtbox: body },
            InvulnerabilityEnded { hurtbox: body }
        ]
    );
}

#[test]
fn a_window_of_no_time_never_opens() {
    let mut world = World::new();
    let body = world.spawn(hurtbox());
    for seconds in [0.0, -1.0, f64::NAN, f64::NEG_INFINITY] {
        assert!(!world.act(move |combat| combat.make_invulnerable(body, seconds)));
        assert!(!world.is_invulnerable(body));
    }
    assert_eq!(world.seen(), []);
}

// Flight

#[test]
fn a_projectile_flies_its_range_and_expires_there() {
    let mut world = World::new();
    let arrow = world.spawn((
        hitbox(),
        Projectile::new_2d(Vec2::new(0.0, 600.0)).range(250.0),
    ));
    assert_eq!(world.fly(arrow, 0.25, &[]), Vec3::new(0.0, 150.0, 0.0));
    assert!(world.exists(arrow));
    assert_eq!(world.seen(), []);

    assert_eq!(world.fly(arrow, 0.25, &[]), Vec3::new(0.0, 100.0, 0.0));
    assert!(!world.exists(arrow));
    assert_eq!(
        world.seen(),
        [Expired {
            projectile: arrow,
            source: arrow,
            payload: "blow",
            at: Vec3::new(0.0, 100.0, 0.0),
        }]
    );
}

#[test]
fn a_projectile_expires_after_its_lifetime() {
    for (projectile, steps) in [
        (Projectile::new_2d(Vec2::X).lifetime(0.5), 50),
        (Projectile::new_2d(Vec2::X), 1000),
        (Projectile::new_2d(Vec2::X).lifetime(f64::NAN), 1),
        (Projectile::new_2d(Vec2::X).range(-1.0), 1),
        (Projectile::new_2d(Vec2::X).range(f32::NAN), 1),
        // Stands still, which is what a mine does.
        (Projectile::new_2d(Vec2::ZERO).lifetime(0.1), 10),
        (Projectile::new_2d(Vec2::NAN).lifetime(0.1), 10),
        (Projectile::new_2d(Vec2::INFINITY).lifetime(0.1), 10),
    ] {
        let mut world = World::new();
        let arrow = world.spawn((hitbox(), projectile.clone()));
        let mut flown = 0;
        while world.exists(arrow) {
            assert!(world.fly(arrow, 0.01, &[]).is_finite());
            flown += 1;
        }
        assert_eq!(flown, steps, "{projectile:?}");
    }
}

#[test]
fn a_projectile_deals_with_what_it_reaches_in_that_order_until_it_is_used_up() {
    let mut world = World::new();
    let [near, middle, far] = [(); 3].map(|()| world.spawn(hurtbox()));
    let arrow = world.spawn((hitbox(), Projectile::new_2d(Vec2::X * 100.0).pierce(2)));
    let contacts = [target(far, 30.0), target(near, 10.0), target(middle, 20.0)];
    assert_eq!(world.fly(arrow, 1.0, &contacts), Vec3::X * 20.0);
    assert!(!world.exists(arrow));
    assert_eq!(world.seen_hits(), [(arrow, near), (arrow, middle)]);
}

#[test]
fn a_projectile_flies_through_who_refuses_it() {
    let mut world = World::new();
    let shooter = world.spawn(());
    let own = world.spawn((hurtbox(), ChildOf(shooter)));
    let ally = world.spawn(hurtbox().team(Team::Red));
    let dodging = world.spawn(hurtbox());
    world.act(move |combat| combat.make_invulnerable(dodging, 9.0));
    let enemy = world.spawn(hurtbox().team(Team::Blue));
    let arrow = world.spawn((
        hitbox().team(Team::Red).by(shooter),
        Projectile::new_2d(Vec2::X * 100.0),
    ));
    // Solid, as a character is whose body is its hurtbox. It is no wall all the same.
    let contacts = [
        wall(own, 1.0),
        wall(ally, 2.0),
        wall(dodging, 3.0),
        wall(enemy, 4.0),
    ];
    assert_eq!(world.fly(arrow, 1.0, &contacts), Vec3::X * 4.0);
    assert_eq!(world.seen_hits(), [(shooter, enemy)]);
}

#[test]
fn a_projectile_is_blocked_by_a_wall_and_spares_what_is_behind() {
    let mut world = World::new();
    let (door, behind) = (world.spawn(()), world.spawn(hurtbox()));
    let trigger = world.spawn(());
    let arrow = world.spawn((hitbox(), Projectile::new_2d(Vec2::X * 100.0)));
    let contacts = [
        target(behind, 30.0),
        wall(door, 20.0),
        target(trigger, 10.0),
    ];
    assert_eq!(world.fly(arrow, 1.0, &contacts), Vec3::X * 20.0);
    assert!(!world.exists(arrow));
    assert_eq!(
        world.seen(),
        [Blocked {
            projectile: arrow,
            by: door,
            source: arrow,
            payload: "blow",
            at: AT,
        }]
    );
}

#[test]
fn a_hurtbox_is_tried_before_a_wall_at_the_same_distance() {
    let mut world = World::new();
    // On both sides of the wall, so that their order as entities doesn't decide it.
    let one = world.spawn(hurtbox());
    let door = world.spawn(());
    let two = world.spawn(hurtbox());
    let arrow = world.spawn((hitbox(), Projectile::new_2d(Vec2::X).pierce(3)));
    world.fly(
        arrow,
        1.0,
        &[wall(door, 0.0), target(two, 0.0), target(one, 0.0)],
    );
    let seen = world.seen();
    assert!(
        matches!(seen[..], [Hit(_), Hit(_), Blocked { .. }]),
        "{seen:?}"
    );
}

#[test]
fn the_shooter_is_not_in_the_way() {
    let mut world = World::new();
    let shooter = world.spawn(());
    let shield = world.spawn(ChildOf(shooter));
    let arrow = world.spawn((hitbox().by(shooter), Projectile::new_2d(Vec2::X)));
    let contacts = [wall(shooter, 0.0), wall(shield, 0.5)];
    assert_eq!(world.fly(arrow, 1.0, &contacts), Vec3::X);
    assert_eq!(world.seen(), []);
}

#[test]
fn a_wall_next_to_a_projectile_in_the_same_level_is_no_shooter() {
    let mut world = World::new();
    let level = world.spawn(());
    let door = world.spawn(ChildOf(level));
    let arrow = world.spawn((hitbox(), Projectile::new_2d(Vec2::X), ChildOf(level)));
    world.fly(arrow, 1.0, &[wall(door, 0.5)]);
    let seen = world.seen();
    assert!(
        matches!(seen[..], [Blocked { by, source, .. }] if by == door && source == level),
        "{seen:?}"
    );
}

// Bevy

#[test]
fn what_is_gone_is_not_hit_and_does_not_hit() {
    let mut world = World::new();
    let (sword, body) = (world.spawn(hitbox()), world.spawn(hurtbox()));
    let shooter = world.spawn(());
    let orphan = world.spawn((hitbox().by(shooter), Projectile::new_2d(Vec2::X)));
    let gone = world.spawn((hitbox(), hurtbox(), Projectile::new_2d(Vec2::X)));
    world.app.world_mut().despawn(gone);
    world.app.world_mut().despawn(shooter);
    world.act(move |combat| {
        for missing in [gone, shooter] {
            assert!(!combat.touch(sword, missing, AT));
            assert!(!combat.hit(sword, missing, AT));
            assert!(!combat.hit(missing, body, AT));
            assert!(!combat.swing(missing, 1.0));
            assert!(!combat.stop(missing));
            assert!(!combat.make_invulnerable(missing, 1.0));
            assert!(!combat.end_invulnerability(missing));
            assert!(combat.hitbox_mut(missing).is_none());
            assert!(combat.hurtbox(missing).is_none());
        }
    });
    assert_eq!(world.fly(gone, 1.0, &[]), Vec3::ZERO);
    assert_eq!(world.seen(), []);

    // What a despawned shooter shot still flies, and still tells who it was.
    world.fly(orphan, 1.0, &[target(body, 0.5)]);
    assert_eq!(world.seen_hits(), [(shooter, body)]);
}

#[test]
fn only_what_happens_counts_as_a_change() {
    #[derive(Resource, Default)]
    struct Changes([usize; 2]);

    let mut world = World::new();
    let sword = world.spawn(hitbox().inactive());
    let body = world.spawn(hurtbox().invulnerable_after_hit(0.05));
    world.app.init_resource::<Changes>().add_systems(
        Last,
        |hitboxes: Query<(), Changed<Hitbox>>,
         hurtboxes: Query<(), Changed<Hurtbox>>,
         mut changes: ResMut<Changes>| {
            changes.0[0] += hitboxes.iter().count();
            changes.0[1] += hurtboxes.iter().count();
        },
    );
    world.step(5);
    world.app.world_mut().resource_mut::<Changes>().0 = [0, 0];

    world.act(move |combat| combat.swing(sword, 0.1));
    world.step(5);
    world.touch(sword, body);
    world.step(20);
    // Swung, landed, over. Hit, vulnerable again.
    assert_eq!(world.app.world().resource::<Changes>().0, [3, 2]);
}

#[test]
fn an_inspector_can_see_a_payload_that_derives_reflect() {
    #[derive(bevy_reflect::Reflect, Clone, Debug)]
    struct Blow {
        damage: f32,
    }

    let mut app = App::new();
    app.register_type::<ouranos_combat::Hitbox<Blow>>()
        .register_type::<ouranos_combat::Hurtbox>();
    let hitbox = ouranos_combat::Hitbox::<Blow>::new(Blow { damage: 7.5 });
    let hitbox: &dyn bevy_reflect::PartialReflect = &hitbox;
    assert!(format!("{hitbox:?}").contains("7.5"));
}
