//! Which interactable is focused, pressing and holding, and the order of messages.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_ecs::system::RunSystemOnce;
use bevy_math::{Quat, Vec3};
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use bevy_transform::prelude::*;
use ouranos_interaction::InteractionKind::{Focused, HoldAbandoned, HoldStarted, Unfocused, Used};
use ouranos_interaction::{
    Interactable, InteractionArea, InteractionKind, InteractionMessage, InteractionPlugin,
    Interactor, InteractorMut, LooksAt, Wants,
};

#[derive(Resource, Default)]
struct Seen(Vec<(Entity, InteractionKind)>);

struct World {
    app: App,
    player: Entity,
}

impl World {
    /// A player who reaches 10 far, and steps of a tenth of a second.
    fn new() -> Self {
        Self::with(Interactor::new_2d(10.0))
    }

    fn with(interactor: Interactor) -> Self {
        let mut app = App::new();
        app.add_plugins((
            TimePlugin,
            TransformPlugin,
            InteractionPlugin::in_schedule(PreUpdate),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )))
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut messages: MessageReader<InteractionMessage>, mut seen: ResMut<Seen>| {
                seen.0
                    .extend(messages.read().map(|m| (m.interactable, m.kind)));
            },
        );
        // An order that only happens to be right today is an error.
        app.edit_schedule(PreUpdate, |schedule| {
            schedule.set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Error,
                ..Default::default()
            });
        });
        let player = app.world_mut().spawn(interactor).id();
        Self { app, player }
    }

    fn thing(&mut self, x: f32, interactable: Interactable) -> Entity {
        let at = Transform::from_xyz(x, 0.0, 0.0);
        self.app.world_mut().spawn((interactable, at)).id()
    }

    /// A step to notice what there is.
    fn settle(&mut self) {
        self.app.update();
    }

    fn step(&mut self, times: u32) {
        for _ in 0..times {
            self.app.update();
        }
    }

    fn player(&self) -> &Interactor {
        self.app.world().get(self.player).unwrap()
    }

    fn change(&mut self, thing: Entity, change: impl FnOnce(&mut Interactable)) {
        change(&mut self.app.world_mut().get_mut(thing).unwrap());
    }

    /// Whether the player has a focus when they stand here.
    fn reaches_from(&mut self, x: f32, y: f32, z: f32) -> bool {
        let mut player = self.app.world_mut().entity_mut(self.player);
        player.insert(Transform::from_xyz(x, y, z));
        self.settle();
        self.player().focused().is_some()
    }

    fn insert(&mut self, entity: Entity, component: impl Bundle) {
        self.app.world_mut().entity_mut(entity).insert(component);
    }

    fn act(&mut self, act: fn(&mut InteractorMut, Entity) -> bool) -> bool {
        let player = self.player;
        self.app
            .world_mut()
            .run_system_once(move |mut interact: InteractorMut| act(&mut interact, player))
            .unwrap()
    }

    fn press(&mut self) -> bool {
        self.act(|interact, player| interact.press(player))
    }

    fn release(&mut self) {
        self.act(|interact, player| {
            interact.release(player);
            true
        });
    }

    /// What was announced since the last call.
    fn seen(&mut self) -> Vec<(Entity, InteractionKind)> {
        self.app.update();
        std::mem::take(&mut self.app.world_mut().resource_mut::<Seen>().0)
    }
}

fn hold(seconds: f64) -> Interactable {
    Interactable {
        hold: seconds,
        ..Default::default()
    }
}

/// A box around the origin of its entity.
fn area(x: f32, y: f32, z: f32) -> InteractionArea {
    InteractionArea {
        size: Vec3::new(x, y, z),
        ..Default::default()
    }
}

fn priority(priority: i32) -> Interactable {
    Interactable {
        priority,
        ..Default::default()
    }
}

#[test]
fn the_nearest_in_reach_is_focused() {
    // In both orders, or the one that happens to come first could win.
    for places in [[8.0, -5.0, 11.0], [-5.0, 11.0, 8.0]] {
        let mut world = World::new();
        let things = places.map(|x| (x, world.thing(x, priority(0))));
        world.settle();
        let (_, near) = things.into_iter().find(|(x, _)| *x == -5.0).unwrap();
        assert_eq!(world.player().focused(), Some(near));
    }
}

#[test]
fn a_higher_priority_beats_a_shorter_distance_but_not_reach() {
    let mut world = World::new();
    world.thing(1.0, priority(0));
    let important = world.thing(9.0, priority(1));
    world.thing(11.0, priority(2));
    world.settle();
    assert_eq!(world.player().focused(), Some(important));
}

#[test]
fn reach_is_measured_to_the_edge() {
    let mut world = World::new();
    let wide = world.thing(
        14.0,
        Interactable {
            radius: 5.0,
            ..Default::default()
        },
    );
    world.settle();
    assert_eq!(world.player().focused(), Some(wide));
}

#[test]
fn a_tall_door_is_reached_at_its_top_and_not_from_far_beside_it() {
    let mut world = World::new();
    let door = world.thing(0.0, priority(0));
    world.insert(door, area(4.0, 100.0, 0.0));
    for (x, y, reaches) in [
        (0.0, 59.0, true),
        (0.0, 61.0, false),
        (11.0, 45.0, true),
        (13.0, 0.0, false),
        // 6 and 8 from its corner is 10, and a little more is too far.
        (7.9, 58.0, true),
        (8.1, 58.0, false),
    ] {
        assert_eq!(world.reaches_from(x, y, 0.0), reaches, "{x}, {y}");
    }
}

#[test]
fn two_boxes_that_overlap_are_in_reach_of_a_hand_that_has_none() {
    let mut world = World::with(Interactor::new_2d(0.0));
    // Both stand on their feet.
    let standing = |size: Vec3| InteractionArea {
        center: Vec3::Y * size.y / 2.0,
        size,
    };
    let table = world.thing(0.0, priority(0));
    world.insert(table, standing(Vec3::new(40.0, 10.0, 0.0)));
    world.insert(world.player, standing(Vec3::new(10.0, 30.0, 0.0)));
    for (x, y, reaches) in [
        (24.0, 0.0, true),
        (26.0, 0.0, false),
        (0.0, 9.0, true),
        (0.0, 11.0, false),
        (0.0, -29.0, true),
        (0.0, -31.0, false),
    ] {
        assert_eq!(world.reaches_from(x, y, 0.0), reaches, "{x}, {y}");
    }
}

#[test]
fn a_box_reaches_something_round_to_its_edge() {
    let mut world = World::with(Interactor::new_2d(1.0));
    world.insert(world.player, area(10.0, 10.0, 0.0));
    world.thing(
        0.0,
        Interactable {
            radius: 3.0,
            ..Default::default()
        },
    );
    assert!(world.reaches_from(8.9, 0.0, 0.0));
    assert!(!world.reaches_from(9.1, 0.0, 0.0));
}

#[test]
fn only_in_3d_a_box_has_a_depth() {
    for (interactor, reaches) in [
        (Interactor::new_2d(1.0), [true, true]),
        (Interactor::new_3d(1.0), [true, false]),
    ] {
        let mut world = World::with(interactor);
        let counter = world.thing(0.0, priority(0));
        world.insert(counter, area(2.0, 2.0, 20.0));
        let seen = [10.9, 11.1].map(|z| world.reaches_from(0.0, 0.0, z));
        assert_eq!(seen, reaches);
    }
}

#[test]
fn a_box_turns_with_its_entity() {
    let mut world = World::with(Interactor::new_3d(1.0));
    let shelf = world.thing(0.0, priority(0));
    let in_front = InteractionArea {
        center: Vec3::Z * 20.0,
        size: Vec3::new(30.0, 2.0, 2.0),
    };
    let quarter = Transform::from_rotation(Quat::from_rotation_y(core::f32::consts::FRAC_PI_2));
    world.insert(shelf, (in_front, quarter));
    assert!(world.reaches_from(20.0, 0.0, 14.0));
    assert!(!world.reaches_from(14.0, 0.0, 20.0));
}

#[test]
fn a_box_stays_as_large_as_it_is_whatever_the_scale() {
    for scale in [0.0, 1.0, 5.0] {
        let mut world = World::new();
        let door = world.thing(0.0, priority(0));
        world.insert(door, area(4.0, 4.0, 0.0));
        world.insert(door, Transform::from_scale(Vec3::splat(scale)));
        assert!(world.reaches_from(11.9, 0.0, 0.0), "{scale}");
        assert!(!world.reaches_from(12.1, 0.0, 0.0), "{scale}");
    }
}

#[test]
fn of_several_boxes_around_someone_the_nearest_middle_is_focused() {
    for places in [[8.0, -5.0], [-5.0, 8.0]] {
        let mut world = World::new();
        let things = places.map(|x| (x, world.thing(x, priority(0))));
        for (_, thing) in things {
            world.insert(thing, area(40.0, 40.0, 0.0));
        }
        world.settle();
        let (_, near) = things.into_iter().find(|(x, _)| *x == -5.0).unwrap();
        assert_eq!(world.player().focused(), Some(near));
    }
}

#[test]
fn what_is_wanted_is_focused_first_but_only_in_reach() {
    let mut world = World::new();
    let clicked = world.thing(9.0, priority(-1));
    let usual = world.thing(1.0, priority(5));
    let far = world.thing(20.0, priority(0));
    let player = world.player;
    world.insert(player, Interactable::default());
    for (wanted, focused) in [
        (Some(clicked), clicked),
        (Some(far), usual),
        (Some(player), usual),
        (None, usual),
    ] {
        world.insert(player, Wants(wanted));
        world.settle();
        assert_eq!(world.player().focused(), Some(focused));
    }

    world.insert(player, Wants(Some(clicked)));
    world.change(clicked, |clicked| clicked.enabled = false);
    world.settle();
    assert_eq!(world.player().focused(), Some(usual));
    world.app.world_mut().despawn(clicked);
    world.settle();
    assert_eq!(world.player().focused(), Some(usual));
}

#[test]
fn an_interactor_that_is_turned_off_lets_go_at_once() {
    let mut world = World::new();
    let chest = world.thing(1.0, hold(5.0));
    world.settle();
    assert!(world.press());
    let turn = |world: &mut World, enabled| {
        let player = world.player;
        let turn = move |mut interact: InteractorMut| {
            assert!(interact.set_enabled(player, enabled));
            assert!(!interact.set_enabled(player, enabled));
            interact.get(player).unwrap().focused()
        };
        world.app.world_mut().run_system_once(turn).unwrap()
    };
    assert_eq!(turn(&mut world, false), None);
    assert!(!world.press());
    assert_eq!(
        world.seen(),
        [
            (chest, Focused),
            (chest, HoldStarted),
            (chest, HoldAbandoned),
            (chest, Unfocused),
        ]
    );
    let player = world.player;
    world.insert(player, LooksAt(Some(chest)));
    world.step(2);
    assert!(!world.player().is_enabled());
    assert_eq!(world.player().focused(), None);

    turn(&mut world, true);
    assert_eq!(world.seen(), [(chest, Focused)]);

    world.app.world_mut().despawn(player);
    assert!(!world.act(|interact, player| interact.set_enabled(player, false)));
}

#[test]
fn only_a_3d_interactor_minds_the_z_axis() {
    for (interactor, reaches) in [
        (Interactor::new_2d(10.0), true),
        (Interactor::new_3d(10.0), false),
    ] {
        let mut world = World::with(interactor);
        let thing = world.thing(0.0, priority(0));
        world
            .app
            .world_mut()
            .get_mut::<Transform>(thing)
            .unwrap()
            .translation
            .z = 100.0;
        world.settle();
        assert_eq!(world.player().focused().is_some(), reaches);
    }
}

#[test]
fn at_the_same_distance_the_focus_stays_put() {
    let mut world = World::new();
    let things = [
        world.thing(5.0, priority(0)),
        world.thing(-5.0, priority(0)),
    ];
    world.settle();
    let first = world.player().focused().unwrap();
    // Moves each to another archetype, and so to another place in the query.
    for thing in things {
        let mut thing = world.app.world_mut().entity_mut(thing);
        thing.insert(Name::new("moved"));
        world.step(2);
    }
    assert_eq!(world.seen(), [(first, Focused)]);
}

#[test]
fn what_is_turned_off_is_not_focused_and_what_is_turned_off_later_is_lost() {
    let mut world = World::new();
    let near = world.thing(1.0, priority(0));
    let far = world.thing(2.0, priority(0));
    world.change(near, |thing| thing.enabled = false);
    world.settle();
    assert_eq!(world.player().focused(), Some(far));

    world.change(far, |thing| thing.enabled = false);
    world.settle();
    assert_eq!(world.player().focused(), None);
    assert_eq!(world.seen(), [(far, Focused), (far, Unfocused)]);
}

#[test]
fn a_focus_that_is_despawned_is_reported_lost() {
    let mut world = World::new();
    let coin = world.thing(1.0, hold(1.0));
    world.settle();
    assert!(world.press());
    world.app.world_mut().despawn(coin);
    world.settle();

    assert_eq!(world.player().focused(), None);
    assert_eq!(
        world.seen(),
        [
            (coin, Focused),
            (coin, HoldStarted),
            (coin, HoldAbandoned),
            (coin, Unfocused),
        ]
    );
}

#[test]
fn an_interactor_never_focuses_itself() {
    let mut world = World::new();
    let player = world.player;
    world
        .app
        .world_mut()
        .entity_mut(player)
        .insert(Interactable::default());
    world.settle();
    assert_eq!(world.player().focused(), None);
}

#[test]
fn looking_at_oneself_is_no_focus_either() {
    let mut world = World::new();
    let player = world.player;
    world
        .app
        .world_mut()
        .entity_mut(player)
        .insert((Interactable::default(), LooksAt(Some(player))));
    world.settle();
    assert_eq!(world.player().focused(), None);
}

#[test]
fn what_was_just_spawned_is_where_it_was_spawned() {
    let mut world = World::new();
    // Bevy places what is there at the start by itself.
    world.step(1);
    world.thing(1000.0, priority(1));
    let near = world.thing(5.0, priority(0));
    // Its parent moves it out of reach.
    let level = Transform::from_xyz(1000.0, 0.0, 0.0);
    let level = world.app.world_mut().spawn(level).id();
    let inside = world.thing(5.0, priority(1));
    let mut inside = world.app.world_mut().entity_mut(inside);
    inside.insert(ChildOf(level));

    world.step(1);
    assert_eq!(world.player().focused(), Some(near));
    world.step(1);
    assert_eq!(world.seen(), [(near, Focused)]);
}

#[test]
fn what_moved_before_the_step_is_where_it_is_now() {
    let mut world = World::new();
    let cart = world.thing(5.0, priority(0));
    world.settle();
    let mut at = world.app.world_mut().get_mut::<Transform>(cart).unwrap();
    at.translation.x = 50.0;
    world.step(1);
    assert_eq!(world.player().focused(), None);
}

#[test]
fn a_press_uses_it_at_once() {
    let mut world = World::new();
    let door = world.thing(1.0, priority(0));
    world.settle();
    assert!(world.press());
    assert_eq!(world.player().hold_progress(), None);
    assert_eq!(world.seen(), [(door, Focused), (door, Used)]);
}

#[test]
fn a_press_with_nothing_to_use_is_left_to_the_game() {
    let mut world = World::new();
    world.settle();
    assert!(!world.press());

    // Focused, but turned off or gone before the next step.
    let door = world.thing(1.0, priority(0));
    world.settle();
    world.change(door, |door| door.enabled = false);
    assert!(!world.press());
    world.change(door, |door| door.enabled = true);
    assert!(world.press());
    world.app.world_mut().despawn(door);
    assert!(!world.press());
}

#[test]
fn a_hold_uses_it_once_when_it_is_complete() {
    let mut world = World::new();
    let chest = world.thing(1.0, hold(0.45));
    world.settle();

    assert!(world.press());
    assert_eq!(world.player().hold_progress(), Some(0.0));
    world.step(2);
    let progress = world.player().hold_progress().unwrap();
    assert!((progress - 0.2 / 0.45).abs() < 0.001);
    assert_eq!(world.seen(), [(chest, Focused), (chest, HoldStarted)]);

    world.step(10);
    assert_eq!(world.player().hold_progress(), None);
    assert_eq!(world.seen(), [(chest, Used)]);
}

#[test]
fn a_hold_that_would_complete_as_its_focus_is_lost_is_abandoned() {
    let mut world = World::new();
    let chest = world.thing(1.0, hold(0.15));
    world.settle();
    world.press();
    world.step(1);
    world.change(chest, |chest| chest.enabled = false);
    world.step(1);
    assert_eq!(
        world.seen(),
        [
            (chest, Focused),
            (chest, HoldStarted),
            (chest, HoldAbandoned),
            (chest, Unfocused),
        ]
    );
}

#[test]
fn letting_go_early_abandons_the_hold() {
    let mut world = World::new();
    let chest = world.thing(1.0, hold(0.5));
    world.settle();
    world.press();
    world.step(2);
    world.release();
    world.release();
    world.step(10);
    assert_eq!(
        world.seen(),
        [
            (chest, Focused),
            (chest, HoldStarted),
            (chest, HoldAbandoned)
        ]
    );
}

#[test]
fn a_new_focus_abandons_the_hold_before_it_is_announced() {
    let mut world = World::new();
    let chest = world.thing(2.0, hold(5.0));
    world.settle();
    world.press();
    let lever = world.thing(1.0, priority(0));
    world.settle();

    assert_eq!(world.player().hold_progress(), None);
    assert_eq!(
        world.seen(),
        [
            (chest, Focused),
            (chest, HoldStarted),
            (chest, HoldAbandoned),
            (chest, Unfocused),
            (lever, Focused),
        ]
    );
}

#[test]
fn using_it_now_skips_the_hold() {
    let mut world = World::new();
    let chest = world.thing(1.0, hold(5.0));
    world.settle();
    assert!(world.act(|interact, player| interact.use_now(player)));
    assert_eq!(world.seen(), [(chest, Focused), (chest, Used)]);
}

#[test]
fn using_it_now_completes_a_hold_that_has_begun() {
    let mut world = World::new();
    let chest = world.thing(1.0, hold(0.25));
    world.settle();
    world.press();
    world.step(1);
    assert!(world.act(|interact, player| interact.use_now(player)));
    assert_eq!(world.player().hold_progress(), None);
    world.step(5);
    assert_eq!(
        world.seen(),
        [(chest, Focused), (chest, HoldStarted), (chest, Used)]
    );
}

#[test]
fn pressing_again_doesnt_start_a_hold_again() {
    let mut world = World::new();
    let chest = world.thing(1.0, hold(0.25));
    world.settle();
    assert!(world.press());
    world.step(2);
    assert!(world.press());
    world.step(1);
    assert_eq!(
        world.seen(),
        [(chest, Focused), (chest, HoldStarted), (chest, Used)]
    );
}

#[test]
fn looks_at_decides_alone_and_from_any_distance() {
    let mut world = World::new();
    world.thing(1.0, priority(9));
    let seen = world.thing(500.0, priority(0));
    let player = world.player;
    world
        .app
        .world_mut()
        .entity_mut(player)
        .insert(LooksAt(Some(seen)));
    world.settle();
    assert_eq!(world.player().focused(), Some(seen));

    world.change(seen, |seen| seen.enabled = false);
    world.settle();
    assert_eq!(world.player().focused(), None);

    // A wall is no interactable.
    let wall = world.app.world_mut().spawn_empty().id();
    world
        .app
        .world_mut()
        .entity_mut(player)
        .insert(LooksAt(Some(wall)));
    world.settle();
    assert_eq!(world.player().focused(), None);
}

#[test]
fn an_interactor_only_changes_when_its_focus_or_its_hold_does() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let mut world = World::new();
    world.thing(1.0, hold(0.25));
    world.app.init_resource::<Changes>().add_systems(
        Last,
        |changed: Query<(), Changed<Interactor>>, mut changes: ResMut<Changes>| {
            changes.0 += changed.iter().count() as u32;
        },
    );
    world.settle();
    world.app.world_mut().resource_mut::<Changes>().0 = 0;

    world.step(5);
    assert_eq!(world.app.world().resource::<Changes>().0, 0);
    world.press();
    world.step(5);
    assert_eq!(world.app.world().resource::<Changes>().0, 3);

    // It is on already.
    assert!(!world.act(|interact, player| interact.set_enabled(player, true)));
    world.step(1);
    assert_eq!(world.app.world().resource::<Changes>().0, 3);
}
