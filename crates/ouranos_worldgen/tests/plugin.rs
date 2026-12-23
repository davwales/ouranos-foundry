//! The plugin: loading chunks around loaders, on the threads that a game would use.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_tasks::{AsyncComputeTaskPool, TaskPoolBuilder};
use bevy_transform::prelude::*;
use glam::{IVec2, Vec3};
use ouranos_worldgen::ChunkMessageKind::{Loaded, Unloaded};
use ouranos_worldgen::{
    ChunkGrid, ChunkLoader, ChunkMessage, ChunkMessageKind, ChunkPos, ChunkWorld, Chunks,
    CurrentWorld, WorldgenPlugin, WorldgenSystems,
};

/// Which world made the chunk, and its first tile.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
struct Made(u32, IVec2);

/// A world that can be watched, and that makes no chunk while a test holds its `gate`.
#[derive(Clone, Default)]
struct Land {
    number: u32,
    begun: Arc<Mutex<Vec<ChunkPos>>>,
    at_once: Arc<AtomicUsize>,
    most_at_once: Arc<AtomicUsize>,
    gate: Arc<Mutex<()>>,
}

impl Land {
    fn new(number: u32) -> Self {
        Self {
            number,
            ..Self::default()
        }
    }

    fn begun(&self) -> Vec<ChunkPos> {
        self.begun.lock().unwrap().clone()
    }
}

impl ChunkWorld for Land {
    type Chunk = Made;

    fn generate(&self, at: ChunkPos, grid: &ChunkGrid) -> Made {
        let at_once = self.at_once.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_at_once.fetch_max(at_once, Ordering::SeqCst);
        self.begun.lock().unwrap().push(at);
        // A test that failed has poisoned it. The thread goes on, for the sake of the other tests.
        drop(self.gate.lock());
        self.at_once.fetch_sub(1, Ordering::SeqCst);
        Made(self.number, grid.first_tile(at))
    }
}

#[derive(Resource, Default)]
struct Seen(Vec<ChunkMessage>);

/// More threads than all of the tests together ever hold, on every machine.
fn start_threads() {
    AsyncComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(24).build());
}

/// Chunks of 10 by 10 tiles, each 1 wide.
fn app() -> App {
    app_with(|plugin| plugin, |_| {})
}

/// `first` adds systems ahead of the plugin's, so that only what they say about order puts them
/// after it.
fn app_with(
    settings: impl FnOnce(WorldgenPlugin<Land>) -> WorldgenPlugin<Land>,
    first: impl FnOnce(&mut App),
) -> App {
    start_threads();
    let mut app = App::new();
    first(&mut app);
    let plugin = WorldgenPlugin::new(ChunkGrid::new_2d(10, 1.0).unwrap());
    app.add_plugins((TaskPoolPlugin::default(), settings(plugin)))
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut messages: MessageReader<ChunkMessage>, mut seen: ResMut<Seen>| {
                seen.0.extend(messages.read());
            },
        );
    // An order that only happens to be right today is an error.
    app.edit_schedule(PreUpdate, |schedule| {
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..Default::default()
        });
    });
    app
}

fn start(app: &mut App, land: &Land) {
    app.insert_resource(CurrentWorld::new(land.clone()));
}

fn loader(app: &mut App, x: f32, y: f32, radius: u8) -> Entity {
    app.world_mut()
        .spawn((ChunkLoader { radius }, Transform::from_xyz(x, y, 0.0)))
        .id()
}

fn move_to(app: &mut App, loader: Entity, x: f32, y: f32) {
    *app.world_mut().get_mut::<Transform>(loader).unwrap() = Transform::from_xyz(x, y, 0.0);
}

/// Only a test that fails takes this long.
const LONG: Duration = Duration::from_secs(30);

/// Goes on until it is so. The threads take as long as they take.
fn update_until(app: &mut App, what: &str, mut is_so: impl FnMut(&App) -> bool) {
    let deadline = Instant::now() + LONG;
    loop {
        app.update();
        if is_so(app) {
            return;
        }
        assert!(Instant::now() < deadline, "never came: {what}");
        std::thread::yield_now();
    }
}

fn all_loaded(app: &App) -> bool {
    app.world().resource::<Chunks>().all_loaded()
}

fn load_all(app: &mut App) {
    update_until(app, "every chunk", all_loaded);
}

/// The chunks that have an entity.
fn there(app: &mut App) -> BTreeSet<ChunkPos> {
    let mut chunks = app.world_mut().query::<&ChunkPos>();
    let there: Vec<_> = chunks.iter(app.world()).copied().collect();
    let count = there.len();
    let there = BTreeSet::from_iter(there);
    assert_eq!(there.len(), count, "a chunk is there twice");
    there
}

fn square(center: (i32, i32), radius: i32) -> BTreeSet<ChunkPos> {
    let across = |center: i32| center - radius..=center + radius;
    across(center.1)
        .flat_map(|y| across(center.0).map(move |x| ChunkPos::new(x, y)))
        .collect()
}

/// What was announced since the last time, without the order in it.
fn news(app: &mut App) -> Vec<(ChunkMessageKind, ChunkPos)> {
    let seen = core::mem::take(&mut app.world_mut().resource_mut::<Seen>().0);
    let mut news: Vec<_> = seen.iter().map(|m| (m.kind, m.at)).collect();
    news.sort_by_key(|(kind, at)| (*kind == Loaded, *at));
    news
}

fn made(app: &App, at: ChunkPos) -> Option<Made> {
    let entity = app.world().resource::<Chunks>().get(at)?;
    app.world().get::<Made>(entity).copied()
}

#[test]
fn a_loader_gets_the_square_of_chunks_around_it() {
    let mut app = app();
    start(&mut app, &Land::new(1));
    loader(&mut app, -5.0, 25.0, 1);

    load_all(&mut app);

    assert_eq!(there(&mut app), square((-1, 2), 1));
    let at = ChunkPos::new(-2, 3);
    let entity = app.world().resource::<Chunks>().get(at).unwrap();
    assert_eq!(app.world().get::<ChunkPos>(entity), Some(&at));
    assert_eq!(made(&app, at), Some(Made(1, IVec2::new(-20, 30))));
    let transform = app.world().get::<Transform>(entity).unwrap();
    assert_eq!(transform.translation, Vec3::new(-20.0, 30.0, 0.0));
    assert_eq!(
        app.world().resource::<Chunks>().get(ChunkPos::new(1, 2)),
        None
    );

    let loaded: Vec<_> = square((-1, 2), 1)
        .into_iter()
        .map(|at| (Loaded, at))
        .collect();
    app.update();
    assert_eq!(news(&mut app), loaded);
}

#[test]
fn a_loader_of_radius_0_gets_the_chunk_it_is_in() {
    let mut app = app();
    start(&mut app, &Land::new(1));
    loader(&mut app, 5.0, 5.0, 0);
    load_all(&mut app);
    assert_eq!(there(&mut app), square((0, 0), 0));
}

#[test]
fn chunks_lie_on_the_ground_of_a_3d_world() {
    let mut app = app();
    app.insert_resource(ChunkGrid::new_3d(10, 1.0).unwrap());
    start(&mut app, &Land::new(1));
    app.world_mut().spawn((
        ChunkLoader { radius: 0 },
        Transform::from_xyz(5.0, 99.0, -5.0),
    ));
    load_all(&mut app);

    let entity = app.world().resource::<Chunks>().get(ChunkPos::new(0, -1));
    let transform = app.world().get::<Transform>(entity.unwrap()).unwrap();
    assert_eq!(transform.translation, Vec3::new(0.0, 0.0, -10.0));
}

#[test]
fn a_loader_that_rides_on_something_loads_where_that_is() {
    let mut app = app();
    let land = Land::new(1);
    start(&mut app, &land);
    let ship = app
        .world_mut()
        .spawn(Transform::from_xyz(500.0, 0.0, 0.0))
        .id();
    let rider = loader(&mut app, 5.0, 5.0, 0);
    app.world_mut().entity_mut(rider).insert(ChildOf(ship));
    load_all(&mut app);
    // Not first where it seems to be before Bevy has worked out its GlobalTransform.
    assert_eq!(land.begun(), [ChunkPos::new(50, 0)]);
}

#[test]
fn the_nearest_chunks_are_made_first() {
    let mut app = app_with(|plugin| plugin.in_flight(1), |_| {});
    let land = Land::new(1);
    start(&mut app, &land);
    loader(&mut app, 5.0, 5.0, 3);
    load_all(&mut app);

    let away: Vec<_> = land
        .begun()
        .iter()
        .map(|at| at.x.pow(2) + at.y.pow(2))
        .collect();
    assert_eq!(away.len(), 49);
    assert!(away.is_sorted(), "{away:?}");
}

#[test]
fn no_more_chunks_are_made_at_once_than_is_allowed() {
    for limit in [1, 3] {
        let mut app = app_with(|plugin| plugin.in_flight(limit), |_| {});
        let land = Land::new(1);
        let held = land.gate.lock().unwrap();
        start(&mut app, &land);
        loader(&mut app, 5.0, 5.0, 2);

        update_until(&mut app, "the first chunks", |_| {
            land.begun().len() == limit
        });
        for _ in 0..10 {
            app.update();
        }
        drop(held);
        load_all(&mut app);
        assert_eq!(land.most_at_once.load(Ordering::SeqCst), limit);
        assert_eq!(land.begun().len(), 25);
    }
}

#[test]
fn walking_on_loads_what_is_ahead_and_unloads_what_is_two_rings_behind() {
    let mut app = app();
    start(&mut app, &Land::new(1));
    let player = loader(&mut app, 5.0, 5.0, 1);
    load_all(&mut app);

    move_to(&mut app, player, 15.0, 5.0);
    app.update();
    load_all(&mut app);
    assert_eq!(there(&mut app), &square((0, 0), 1) | &square((1, 0), 1));

    app.update();
    news(&mut app);
    move_to(&mut app, player, 25.0, 5.0);
    app.update();
    let gone = [-1, 0, 1].map(|y| (Unloaded, ChunkPos::new(-1, y)));
    assert_eq!(news(&mut app)[..3], gone);
    load_all(&mut app);
    assert_eq!(there(&mut app), &square((1, 0), 1) | &square((2, 0), 1));
}

#[test]
fn going_back_and_forth_over_a_border_does_nothing() {
    let mut app = app();
    let land = Land::new(1);
    start(&mut app, &land);
    let player = loader(&mut app, 9.0, 9.0, 1);
    let corners = [(9.0, 9.0), (11.0, 9.0), (11.0, 11.0), (9.0, 11.0)];
    for (x, y) in corners {
        move_to(&mut app, player, x, y);
        app.update();
        load_all(&mut app);
    }
    app.update();
    news(&mut app);
    let begun = land.begun().len();

    for _ in 0..5 {
        for (x, y) in corners {
            move_to(&mut app, player, x, y);
            app.update();
            assert!(all_loaded(&app));
        }
    }
    assert_eq!(news(&mut app), []);
    assert_eq!(land.begun().len(), begun);
}

#[test]
fn another_radius_works_at_once() {
    let mut app = app();
    start(&mut app, &Land::new(1));
    let player = loader(&mut app, 5.0, 5.0, 0);
    load_all(&mut app);

    app.world_mut()
        .get_mut::<ChunkLoader>(player)
        .unwrap()
        .radius = 3;
    app.update();
    assert!(!all_loaded(&app));
    load_all(&mut app);
    assert_eq!(there(&mut app), square((0, 0), 3));

    app.world_mut()
        .get_mut::<ChunkLoader>(player)
        .unwrap()
        .radius = 0;
    app.update();
    assert!(all_loaded(&app));
    assert_eq!(there(&mut app), square((0, 0), 1));
}

#[test]
fn loaders_share_chunks_and_each_keeps_its_own() {
    let mut app = app();
    let land = Land::new(1);
    start(&mut app, &land);
    let player = loader(&mut app, 5.0, 5.0, 1);
    loader(&mut app, 15.0, 5.0, 1);
    let far = loader(&mut app, 1005.0, 5.0, 0);
    load_all(&mut app);

    let near = &square((0, 0), 1) | &square((1, 0), 1);
    let all = &near | &square((100, 0), 0);
    assert_eq!(there(&mut app), all);
    assert_eq!(land.begun().len(), all.len());

    app.world_mut().despawn(player);
    app.update();
    assert_eq!(there(&mut app), all, "the other one still keeps them");

    app.world_mut().despawn(far);
    app.update();
    assert_eq!(there(&mut app), near);
}

#[test]
fn without_a_loader_or_a_world_nothing_is_loaded() {
    let mut app = app();
    let player = loader(&mut app, 5.0, 5.0, 1);
    app.update();
    assert!(!all_loaded(&app));

    start(&mut app, &Land::new(1));
    load_all(&mut app);
    app.world_mut().despawn(player);
    app.update();
    assert!(!all_loaded(&app));
    assert_eq!(there(&mut app), BTreeSet::new());
}

#[test]
fn removing_the_world_clears_it_and_inserting_one_starts_it_again() {
    let mut app = app();
    start(&mut app, &Land::new(1));
    loader(&mut app, 5.0, 5.0, 1);
    load_all(&mut app);
    app.update();
    news(&mut app);

    app.world_mut().remove_resource::<CurrentWorld<Land>>();
    app.update();
    assert!(!all_loaded(&app));
    assert_eq!(there(&mut app), BTreeSet::new());
    let gone: Vec<_> = square((0, 0), 1)
        .into_iter()
        .map(|at| (Unloaded, at))
        .collect();
    assert_eq!(news(&mut app), gone);

    start(&mut app, &Land::new(2));
    load_all(&mut app);
    assert_eq!(made(&app, ChunkPos::new(0, 0)).unwrap().0, 2);
}

#[test]
fn a_replaced_world_leaves_nothing_behind_not_even_a_chunk_that_was_being_made() {
    let mut app = app();
    let old = Land::new(1);
    let held = old.gate.lock().unwrap();
    loader(&mut app, 5.0, 5.0, 1);
    start(&mut app, &Land::new(0));
    load_all(&mut app);

    start(&mut app, &old);
    update_until(&mut app, "the first chunks", |_| old.begun().len() == 8);
    let new = Land::new(2);
    start(&mut app, &new);
    app.update();
    drop(held);
    load_all(&mut app);
    update_until(&mut app, "the late chunks", |_| {
        old.at_once.load(Ordering::SeqCst) == 0
    });
    app.update();

    assert_eq!(there(&mut app), square((0, 0), 1));
    let mut all = app.world_mut().query::<&Made>();
    assert!(all.iter(app.world()).all(|made| made.0 == 2));
    assert_eq!(new.begun().len(), 9);
}

#[test]
fn a_chunk_that_is_no_longer_wanted_when_it_is_done_is_dropped() {
    let mut app = app();
    let land = Land::new(1);
    let held = land.gate.lock().unwrap();
    start(&mut app, &land);
    let player = loader(&mut app, 5.0, 5.0, 0);
    update_until(&mut app, "the first chunk", |_| land.begun().len() == 1);

    move_to(&mut app, player, 1005.0, 5.0);
    update_until(&mut app, "the next chunk", |_| land.begun().len() == 2);
    drop(held);
    load_all(&mut app);
    app.update();
    assert_eq!(there(&mut app), square((100, 0), 0));
    assert_eq!(news(&mut app), [(Loaded, ChunkPos::new(100, 0))]);
}

#[test]
fn a_chunk_that_the_game_despawns_is_made_again() {
    let mut app = app();
    start(&mut app, &Land::new(1));
    loader(&mut app, 5.0, 5.0, 1);
    load_all(&mut app);
    app.update();
    news(&mut app);

    let at = ChunkPos::new(1, 0);
    let old = app.world().resource::<Chunks>().get(at).unwrap();
    app.world_mut().despawn(old);
    app.update();
    assert!(!all_loaded(&app));
    load_all(&mut app);
    app.update();

    assert_ne!(app.world().resource::<Chunks>().get(at), Some(old));
    assert_eq!(there(&mut app), square((0, 0), 1));
    assert_eq!(news(&mut app), [(Unloaded, at), (Loaded, at)]);
}

#[test]
fn a_loader_at_an_absurd_position_is_harmless() {
    let mut app = app();
    let land = Land::new(1);
    start(&mut app, &land);
    let lost = loader(&mut app, f32::NAN, 5.0, 1);
    app.update();
    assert!(!all_loaded(&app));
    assert_eq!(land.begun(), []);

    for far in [1e30, -1e30] {
        move_to(&mut app, lost, far, far);
        app.update();
        load_all(&mut app);
    }
    move_to(&mut app, lost, 5.0, 5.0);
    app.update();
    load_all(&mut app);
    assert_eq!(there(&mut app), square((0, 0), 1));
}

#[test]
fn an_unloaded_chunk_is_gone_with_its_children_when_the_message_is_read() {
    #[derive(Resource, Default)]
    struct Read(Vec<(ChunkMessageKind, bool)>);

    let mut app = app_with(
        |plugin| plugin,
        |app| {
            app.init_resource::<Read>().add_systems(
                PreUpdate,
                (|mut messages: MessageReader<ChunkMessage>,
                  chunks: Query<&Made>,
                  lookup: Res<Chunks>,
                  mut read: ResMut<Read>| {
                    for message in messages.read() {
                        let is_there = chunks.contains(message.entity);
                        assert_eq!(lookup.get(message.at).is_some(), is_there);
                        read.0.push((message.kind, is_there));
                    }
                })
                .after(WorldgenSystems),
            );
        },
    );
    start(&mut app, &Land::new(1));
    let player = loader(&mut app, 5.0, 5.0, 0);
    load_all(&mut app);
    // The system after the set has read it in the very step that loaded it.
    assert_eq!(app.world().resource::<Read>().0, [(Loaded, true)]);

    let chunk = app.world().resource::<Chunks>().get(ChunkPos::new(0, 0));
    let ruin = app.world_mut().spawn(ChildOf(chunk.unwrap())).id();
    app.world_mut().despawn(player);
    app.update();
    assert_eq!(app.world().resource::<Read>().0[1..], [(Unloaded, false)]);
    assert!(app.world().get_entity(ruin).is_err());
}

#[test]
fn in_one_step_chunks_are_unloaded_before_others_are_loaded() {
    let mut app = app();
    let land = Land::new(1);
    start(&mut app, &land);
    let player = loader(&mut app, 5.0, 5.0, 0);
    load_all(&mut app);

    // A second loader has its chunk ready in the step in which the first one is despawned.
    let held = land.gate.lock().unwrap();
    loader(&mut app, -1005.0, 5.0, 0);
    update_until(&mut app, "the second chunk", |_| land.begun().len() == 2);
    app.world_mut().resource_mut::<Seen>().0.clear();
    drop(held);
    app.world_mut().despawn(player);
    let deadline = Instant::now() + LONG;
    while land.at_once.load(Ordering::SeqCst) > 0 {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    update_until(&mut app, "both", |app| {
        app.world().resource::<Seen>().0.len() == 2
    });

    let seen = &app.world().resource::<Seen>().0;
    assert_eq!([seen[0].kind, seen[1].kind], [Unloaded, Loaded]);
}

#[test]
fn chunks_only_count_as_changed_when_one_comes_or_goes() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let mut app = app();
    app.init_resource::<Changes>().add_systems(
        Update,
        |chunks: Res<Chunks>, mut changes: ResMut<Changes>| {
            changes.0 += u32::from(chunks.is_changed());
        },
    );
    let land = Land::new(1);
    let held = land.gate.lock().unwrap();
    start(&mut app, &land);
    app.update();
    app.world_mut().resource_mut::<Changes>().0 = 0;

    loader(&mut app, 5.0, 5.0, 0);
    update_until(&mut app, "the chunk", |_| land.begun().len() == 1);
    assert_eq!(app.world().resource::<Changes>().0, 0);
    drop(held);
    load_all(&mut app);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(app.world().resource::<Changes>().0, 1);
}

#[test]
fn a_chunk_can_be_several_components_and_place_itself() {
    #[derive(Component)]
    struct Ruins(usize);

    struct Hills;
    impl ChunkWorld for Hills {
        type Chunk = (Made, Ruins, Transform);

        fn generate(&self, at: ChunkPos, grid: &ChunkGrid) -> Self::Chunk {
            let ruins = grid.tiles(at).filter(|tile| tile.x == tile.y).count();
            (
                Made(0, grid.first_tile(at)),
                Ruins(ruins),
                Transform::from_xyz(0.0, 0.0, 7.0),
            )
        }
    }

    start_threads();
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        WorldgenPlugin::<Hills>::new(ChunkGrid::new_2d(4, 1.0).unwrap()),
    ))
    .insert_resource(CurrentWorld::new(Hills));
    loader(&mut app, 0.0, 0.0, 0);
    load_all(&mut app);

    let mut chunks = app.world_mut().query::<(&Made, &Ruins, &Transform)>();
    let (made, ruins, transform) = chunks.single(app.world()).unwrap();
    assert_eq!(
        (made.1, ruins.0, transform.translation.z),
        (IVec2::ZERO, 4, 7.0)
    );
}
