//! The plugin: walking in a schedule, announcing it, and finding a way around others.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_ecs::system::RunSystemOnce;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use glam::{IVec2, ivec2};
use ouranos_grid::WalkReport::{self, Blocked, Finished, Reached, SetOff};
use ouranos_grid::{GridMap, GridPlugin, GridSystems, Pathfinder, WalkMessage, Walker};

/// Two corridors, joined at both ends and in the middle.
///
/// ```text
/// .....
/// .#.#.
/// .....
/// ```
#[derive(Resource)]
struct Level {
    wall: Option<IVec2>,
}

impl GridMap for Level {
    fn cost(&self, cell: IVec2) -> Option<u32> {
        let is_inside = (0..5).contains(&cell.x) && (0..3).contains(&cell.y);
        let is_wall = cell.y == 1 && cell.x % 2 == 1 || Some(cell) == self.wall;
        (is_inside && !is_wall).then_some(1)
    }
}

type WalkerMut<'w, 's> = ouranos_grid::WalkerMut<'w, 's, Level>;

#[derive(Resource, Default)]
struct Seen(Vec<(Entity, WalkReport)>);

fn plugin() -> GridPlugin<Level> {
    GridPlugin::new(Pathfinder::four_ways())
}

fn app() -> App {
    app_with(plugin(), |_| {})
}

/// Frames of a quarter of a second. `first` adds systems ahead of the plugin's, so that only what
/// they say about order puts them after it.
fn app_with(plugin: GridPlugin<Level>, first: impl FnOnce(&mut App)) -> App {
    let mut app = App::new();
    first(&mut app);
    app.add_plugins((TimePlugin, plugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            250,
        )))
        .insert_resource(Level { wall: None })
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut messages: MessageReader<WalkMessage>, mut seen: ResMut<Seen>| {
                seen.0.extend(messages.read().map(|m| (m.entity, m.report)));
            },
        );
    // An order that only happens to be right today is an error.
    app.edit_schedule(FixedUpdate, |schedule| {
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..Default::default()
        });
    });
    app.update();
    app
}

/// Someone who walks four cells per second: one in each frame.
fn spawn(app: &mut App, x: i32, y: i32) -> Entity {
    app.world_mut().spawn(Walker::new(ivec2(x, y), 4.0)).id()
}

fn run<M, T: 'static>(app: &mut App, system: impl IntoSystem<(), T, M> + 'static) -> T {
    app.world_mut().run_system_once(system).unwrap()
}

fn go_to(app: &mut App, entity: Entity, x: i32, y: i32) -> bool {
    run(app, move |mut walkers: WalkerMut| {
        walkers.go_to(entity, ivec2(x, y))
    })
}

fn cell(app: &App, entity: Entity) -> IVec2 {
    app.world().get::<Walker>(entity).unwrap().cell()
}

fn path(app: &App, entity: Entity) -> Vec<IVec2> {
    app.world().get::<Walker>(entity).unwrap().path().collect()
}

/// Lets frames pass, and takes what was announced in them.
fn frames(app: &mut App, count: u32) -> Vec<(Entity, WalkReport)> {
    // The fixed steps don't fit evenly into the frames, so the last one may come a frame later.
    for _ in 0..=count {
        app.update();
    }
    std::mem::take(&mut app.world_mut().resource_mut::<Seen>().0)
}

#[test]
fn a_walk_is_announced_in_the_order_it_happened() {
    let mut app = app();
    let walker = spawn(&mut app, 0, 0);
    assert!(go_to(&mut app, walker, 0, 2));

    let seen = frames(&mut app, 2);

    let [start, middle, end] = [0, 1, 2].map(|y| ivec2(0, y));
    let expected = [
        SetOff {
            from: start,
            to: middle,
        },
        Reached(middle),
        SetOff {
            from: middle,
            to: end,
        },
        Reached(end),
        Finished(end),
    ];
    assert_eq!(seen, expected.map(|report| (walker, report)));
}

#[test]
fn two_sent_into_the_same_free_cell_do_not_both_get_it() {
    // In both orders, for Bevy may have them in either.
    for is_reversed in [false, true] {
        let mut app = app();
        let mut places = [0, 2];
        if is_reversed {
            places.reverse();
        }
        let both = places.map(|x| spawn(&mut app, x, 0));
        for walker in both {
            assert!(go_to(&mut app, walker, 1, 0));
        }

        let seen = frames(&mut app, 1);
        let blocked: Vec<_> = seen
            .iter()
            .filter(|(_, it)| matches!(it, Blocked(_)))
            .collect();
        assert_eq!(blocked.len(), 1);
        let loser = blocked[0].0;
        let winner = both.into_iter().find(|it| *it != loser).unwrap();
        assert_eq!(cell(&app, winner), ivec2(1, 0));

        // And the other can still move.
        let from = cell(&app, loser);
        assert!(go_to(&mut app, loser, from.x, 1));
        assert_eq!(
            frames(&mut app, 1).last(),
            Some(&(loser, Finished(ivec2(from.x, 1))))
        );
    }
}

#[test]
fn a_blocked_walk_arrives_when_the_way_is_clear_and_it_is_asked_again() {
    let mut app = app();
    let walker = spawn(&mut app, 0, 0);
    assert!(go_to(&mut app, walker, 0, 2));
    app.world_mut().resource_mut::<Level>().wall = Some(ivec2(0, 1));
    assert_eq!(frames(&mut app, 2), [(walker, Blocked(ivec2(0, 1)))]);

    app.world_mut().resource_mut::<Level>().wall = None;
    assert_eq!(frames(&mut app, 2), []);
    assert!(go_to(&mut app, walker, 0, 2));
    assert_eq!(
        frames(&mut app, 2).last(),
        Some(&(walker, Finished(ivec2(0, 2))))
    );
}

#[test]
fn it_goes_around_others_or_up_to_them_if_there_is_no_way_around() {
    let mut app = app();
    let walker = spawn(&mut app, 0, 0);
    let in_the_way = spawn(&mut app, 1, 0);
    assert!(go_to(&mut app, walker, 2, 0));
    let around = [(0, 1), (0, 2), (1, 2), (2, 2), (2, 1), (2, 0)];
    assert_eq!(path(&app, walker), around.map(IVec2::from));

    // Up to somebody, also around somebody else.
    let further = spawn(&mut app, 2, 0);
    assert!(go_to(&mut app, walker, 2, 0));
    assert_eq!(path(&app, walker), around.map(IVec2::from));
    app.world_mut().despawn(further);
    assert!(go_to(&mut app, walker, 1, 0));
    assert_eq!(path(&app, walker), [ivec2(1, 0)]);
    assert_eq!(frames(&mut app, 1), [(walker, Blocked(ivec2(1, 0)))]);

    // Both ways are taken, but may be free by the time it gets there.
    spawn(&mut app, 0, 2);
    assert!(go_to(&mut app, walker, 2, 0));
    assert_eq!(path(&app, walker), [ivec2(1, 0), ivec2(2, 0)]);
    app.world_mut().despawn(in_the_way);
    assert_eq!(
        frames(&mut app, 2).last(),
        Some(&(walker, Finished(ivec2(2, 0))))
    );
}

#[test]
fn where_one_can_go_is_around_others_and_not_into_them() {
    let mut app = app();
    let walker = spawn(&mut app, 0, 0);
    let other = spawn(&mut app, 1, 0);
    let mut reach = |points| {
        run(&mut app, move |walkers: WalkerMut| {
            walkers.reachable(walker, points)
        })
    };
    assert_eq!(reach(2.0), [(ivec2(0, 1), 1.0), (ivec2(0, 2), 2.0)]);
    // Every cell but the walls and those that are taken. The first behind the other is far.
    let all = reach(100.0);
    assert_eq!(all.len(), 11);
    assert!(all.contains(&(ivec2(2, 0), 6.0)));

    assert!(go_to(&mut app, walker, 2, 0));
    assert_eq!(path(&app, walker).len(), 6);

    app.world_mut().despawn(other);
    app.world_mut().despawn(walker);
    let gone = run(&mut app, move |walkers: WalkerMut| {
        walkers.reachable(walker, 100.0)
    });
    assert_eq!(gone, []);
}

#[test]
fn without_a_path_nothing_changes() {
    let mut app = app();
    let walker = spawn(&mut app, 0, 0);
    let bare = app.world_mut().spawn_empty().id();
    let gone = spawn(&mut app, 4, 2);
    app.world_mut().despawn(gone);

    assert!(go_to(&mut app, walker, 4, 0));
    let before = path(&app, walker);
    assert!(!go_to(&mut app, walker, 1, 1));
    assert!(!go_to(&mut app, walker, 40, 0));
    assert_eq!(path(&app, walker), before);
    assert!(!go_to(&mut app, bare, 0, 0));
    assert!(!go_to(&mut app, gone, 0, 0));

    app.world_mut().remove_resource::<Level>();
    assert!(!go_to(&mut app, walker, 0, 1));
}

#[test]
fn it_is_known_who_is_in_a_cell() {
    let mut app = app();
    let walker = spawn(&mut app, 0, 0);
    let bare = app.world_mut().spawn_empty().id();
    assert!(go_to(&mut app, walker, 1, 0));
    // Only as far as that it has set off.
    app.world_mut()
        .get_mut::<Walker>(walker)
        .unwrap()
        .set_speed(0.5);
    frames(&mut app, 0);

    run(&mut app, move |mut walkers: WalkerMut| {
        assert_eq!(walkers.at(ivec2(1, 0)), Some(walker));
        assert_eq!(walkers.at(ivec2(0, 0)), None);
        assert!(!walkers.is_free(ivec2(1, 0)));
        assert!(walkers.is_free(ivec2(0, 0)));
        assert!(!walkers.is_free(ivec2(1, 1)));
        assert_eq!(walkers.get(walker).unwrap().cell(), ivec2(1, 0));
        assert!(walkers.get(bare).is_none() && walkers.get_mut(bare).is_none());
        walkers.get_mut(walker).unwrap().place(ivec2(4, 2));
        assert_eq!(walkers.at(ivec2(4, 2)), Some(walker));
    });
    app.world_mut().remove_resource::<Level>();
    run(&mut app, |walkers: WalkerMut| {
        assert!(!walkers.is_free(ivec2(0, 0)))
    });
}

#[test]
fn without_a_map_everybody_stands_still_and_keeps_their_path() {
    let mut app = app();
    let walker = spawn(&mut app, 0, 0);
    assert!(go_to(&mut app, walker, 4, 0));
    frames(&mut app, 0);
    let level = app.world_mut().remove_resource::<Level>().unwrap();
    app.update();
    let at = |app: &App, fraction| {
        let walker = app.world().get::<Walker>(walker).unwrap();
        walker.position_between(fraction)
    };
    let (before, there) = (at(&app, 0.0), at(&app, 1.0));
    assert_eq!(before, there);
    app.world_mut().resource_mut::<Seen>().0.clear();
    assert_eq!(frames(&mut app, 3), []);
    assert_eq!(at(&app, 1.0), there);

    app.world_mut().insert_resource(level);
    assert_eq!(
        frames(&mut app, 4).last(),
        Some(&(walker, Finished(ivec2(4, 0))))
    );
}

#[test]
fn whoever_is_despawned_leaves_the_cell_free_and_the_messages_readable() {
    let mut app = app_with(plugin().in_schedule(Update), |_| {});
    let (gone, walker) = (spawn(&mut app, 1, 0), spawn(&mut app, 0, 0));
    assert!(go_to(&mut app, gone, 2, 0));
    app.update();
    app.world_mut().despawn(gone);
    assert!(go_to(&mut app, walker, 2, 0));
    let seen = frames(&mut app, 3);
    assert_eq!(seen[0].0, gone);
    assert_eq!(seen.last(), Some(&(walker, Finished(ivec2(2, 0)))));
}

#[test]
fn a_system_after_the_set_reads_a_step_in_the_same_run() {
    #[derive(Resource, Default)]
    struct Steps(u32);

    let mut app = app_with(plugin(), |app| {
        app.init_resource::<Steps>().add_systems(
            FixedUpdate,
            (|mut messages: MessageReader<WalkMessage>,
              walkers: Query<&Walker>,
              mut steps: ResMut<Steps>| {
                for message in messages.read() {
                    if let SetOff { to, .. } = message.report {
                        let walker = walkers.get(message.entity).unwrap();
                        // Read a run later, it would be a sixteenth of the way further.
                        assert_eq!(walker.cell(), to);
                        assert!((walker.position() - to.as_vec2()).length() > 0.9);
                        steps.0 += 1;
                    }
                }
            })
            .after(GridSystems),
        );
    });
    let walker = spawn(&mut app, 0, 0);
    assert!(go_to(&mut app, walker, 4, 0));
    frames(&mut app, 4);
    assert_eq!(app.world().resource::<Steps>().0, 4);
}

#[test]
fn it_walks_in_the_schedule_it_is_given() {
    let mut app = app_with(plugin().in_schedule(PreUpdate), |_| {});
    let walker = spawn(&mut app, 0, 0);
    assert!(go_to(&mut app, walker, 1, 0));
    // Too short a frame for `FixedUpdate` to run in.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)));
    app.update();
    let there = app.world().get::<Walker>(walker).unwrap().position();
    assert!((there.x - 0.004).abs() < 1e-6, "{there}");
}

#[test]
fn getting_closer_to_a_cell_is_no_change() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let mut app = app_with(plugin().in_schedule(PreUpdate), |_| {});
    app.init_resource::<Changes>().add_systems(
        Last,
        |changed: Query<(), Changed<Walker>>, mut changes: ResMut<Changes>| {
            changes.0 += changed.iter().count() as u32;
        },
    );
    let walker = app.world_mut().spawn(Walker::new(IVec2::ZERO, 1.0)).id();
    assert!(go_to(&mut app, walker, 1, 0));
    app.update();
    app.world_mut().resource_mut::<Changes>().0 = 0;

    // It has set off, needs three more frames to arrive, and then stands there.
    for changes in [0, 0, 1, 1, 1] {
        app.update();
        assert_eq!(app.world().resource::<Changes>().0, changes);
    }
}

#[test]
fn an_inspector_can_see_a_walker() {
    let app = app();
    let registry = app.world().resource::<AppTypeRegistry>().read();
    let walker = registry.get(core::any::TypeId::of::<Walker>()).unwrap();
    assert!(walker.data::<ReflectComponent>().is_some());
}
