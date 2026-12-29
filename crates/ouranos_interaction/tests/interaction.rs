//! Which interactable is focused, pressing and holding, and the order of messages.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_ecs::system::RunSystemOnce;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use bevy_transform::prelude::*;
use ouranos_interaction::InteractionKind::{Focused, HoldAbandoned, HoldStarted, Unfocused, Used};
use ouranos_interaction::{
    Interactable, InteractionKind, InteractionMessage, InteractionPlugin, Interactor,
    InteractorMut, LooksAt,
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
}
