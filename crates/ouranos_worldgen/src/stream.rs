use core::marker::PhantomData;
use core::ops::Deref;
use std::collections::BTreeMap;
use std::sync::Arc;

use bevy_app::{App, Plugin, PreUpdate};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entities;
use bevy_ecs::prelude::*;
use bevy_reflect::prelude::*;
use bevy_tasks::futures::check_ready;
use bevy_tasks::{AsyncComputeTaskPool, Task, TaskPool};
use bevy_transform::components::Transform;
use bevy_transform::helper::TransformHelper;

use crate::{ChunkGrid, ChunkPos};

/// The game's world, as the stream sees it: something that can make any chunk.
pub trait ChunkWorld: Send + Sync + 'static {
    /// What the entity of a chunk gets: a component of the game, or a tuple of several.
    type Chunk: Bundle;

    /// Makes a chunk. This runs on a background thread, for several chunks at once and in any
    /// order. So use only what is in `self`, and give the same chunk each time it is asked for.
    fn generate(&self, at: ChunkPos, grid: &ChunkGrid) -> Self::Chunk;
}

/// The world that is there now. A resource: insert it to start a world or to replace the one
/// before it, and remove it to clear all chunks away.
#[derive(Resource)]
pub struct CurrentWorld<W: ChunkWorld>(Arc<W>);

impl<W: ChunkWorld> CurrentWorld<W> {
    /// Makes this the world, once it is inserted.
    #[must_use]
    pub fn new(world: W) -> Self {
        Self(Arc::new(world))
    }
}

impl<W: ChunkWorld> Deref for CurrentWorld<W> {
    type Target = W;

    fn deref(&self) -> &W {
        &self.0
    }
}

/// Keeps the chunks around its entity loaded: a player, or a place where things have to go on.
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
#[require(Transform)]
pub struct ChunkLoader {
    /// How many chunks it loads in every direction, besides the one it is in.
    pub radius: u8,
}

/// Which chunks are loaded. A resource.
#[derive(Resource, Debug)]
pub struct Chunks {
    loaded: BTreeMap<ChunkPos, Entity>,
    all_loaded: bool,
    in_flight: usize,
}

impl Chunks {
    /// The entity of a chunk, if it is loaded. One that the game despawned is listed until the next
    /// step.
    #[must_use]
    pub fn get(&self, at: ChunkPos) -> Option<Entity> {
        self.loaded.get(&at).copied()
    }

    /// Whether every loader has all of its chunks, so that a loading screen can go. False while
    /// there is no world or no loader.
    #[must_use]
    pub fn all_loaded(&self) -> bool {
        self.all_loaded
    }
}

/// A chunk came or went.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkMessage {
    /// Which chunk.
    pub at: ChunkPos,
    /// Its entity. When the chunk is unloaded, the entity is gone by the time this is read.
    pub entity: Entity,
    /// What happened.
    pub kind: ChunkMessageKind,
}

/// What can happen to a chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkMessageKind {
    /// It has its entity, with all that `generate` gave it.
    Loaded,
    /// No loader is near it any more, its world is gone, or the game despawned it.
    Unloaded,
}

/// Loads the chunks of a [`CurrentWorld`] around every [`ChunkLoader`].
pub struct WorldgenPlugin<W> {
    grid: ChunkGrid,
    in_flight: usize,
    world: PhantomData<fn() -> W>,
}

impl<W: ChunkWorld> WorldgenPlugin<W> {
    /// Divides the world like this.
    #[must_use]
    pub fn new(grid: ChunkGrid) -> Self {
        Self {
            grid,
            in_flight: 8,
            world: PhantomData,
        }
    }

    /// Makes this many chunks at once instead of 8. More fill the world sooner. Fewer give a
    /// smoother frame rate, as this is also the most that can arrive in one frame.
    #[must_use]
    pub fn in_flight(mut self, chunks: usize) -> Self {
        self.in_flight = chunks.max(1);
        self
    }
}

impl<W: ChunkWorld> Plugin for WorldgenPlugin<W> {
    fn build(&self, app: &mut App) {
        app.register_type::<ChunkLoader>()
            .register_type::<ChunkPos>()
            .add_message::<ChunkMessage>()
            .insert_resource(self.grid)
            .insert_resource(Chunks {
                loaded: BTreeMap::new(),
                all_loaded: false,
                in_flight: self.in_flight,
            })
            // Not in FixedUpdate: behind a loading screen a game may well pause its time.
            .add_systems(PreUpdate, stream::<W>.in_set(WorldgenSystems));
    }
}

/// Where chunks come and go, in `PreUpdate`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldgenSystems;

fn stream<W: ChunkWorld>(
    world: Option<Res<CurrentWorld<W>>>,
    grid: Res<ChunkGrid>,
    loaders: Query<(Entity, &ChunkLoader)>,
    transforms: TransformHelper,
    entities: &Entities,
    // What the chunks are made from.
    mut source: Local<Option<(Arc<W>, ChunkGrid)>>,
    // What is being made. To drop a task is to give up its chunk, even one that is done.
    mut tasks: Local<BTreeMap<ChunkPos, Task<W::Chunk>>>,
    mut chunks: ResMut<Chunks>,
    mut messages: MessageWriter<ChunkMessage>,
    mut commands: Commands,
) {
    let current = world.map(|world| (world.0.clone(), *grid));
    let is_same = match (&current, &*source) {
        (Some(new), Some(old)) => Arc::ptr_eq(&new.0, &old.0) && new.1 == old.1,
        (None, None) => true,
        _ => false,
    };
    if !is_same {
        tasks.clear();
        *source = current;
    }

    let mut areas = Vec::new();
    for (entity, loader) in loaders.iter().filter(|_| source.is_some()) {
        // Not from its GlobalTransform, which a loader spawned just now doesn't have yet.
        if let Ok(transform) = transforms.compute_global_transform(entity)
            && transform.translation().is_finite()
        {
            let center = grid.chunk_at(transform.translation());
            areas.push((center, i32::from(loader.radius)));
        }
    }
    // One ring more than is loaded, so that going back and forth over a border does nothing.
    let is_kept = |at: ChunkPos| {
        areas.iter().any(|(center, radius)| {
            let away = at.x.abs_diff(center.x).max(at.y.abs_diff(center.y));
            away <= radius.unsigned_abs() + 1
        })
    };

    let mut news = Vec::new();
    let Chunks {
        loaded,
        all_loaded,
        in_flight,
    } = chunks.bypass_change_detection();
    loaded.retain(|&at, &mut entity| {
        let stays = is_same && is_kept(at) && entities.contains_spawned(entity);
        if !stays {
            commands.entity(entity).try_despawn();
            let kind = ChunkMessageKind::Unloaded;
            news.push(ChunkMessage { at, entity, kind });
        }
        stays
    });
    tasks.retain(|&at, task| {
        if !is_kept(at) {
            return false;
        }
        let Some(chunk) = check_ready(task) else {
            return true;
        };
        let corner = Transform::from_translation(grid.corner(grid.first_tile(at)));
        // Inserted second, so that a game that gives a Transform of its own has its way.
        let entity = commands.spawn((at, corner)).insert(chunk).id();
        loaded.insert(at, entity);
        let kind = ChunkMessageKind::Loaded;
        news.push(ChunkMessage { at, entity, kind });
        false
    });

    let mut missing = Vec::new();
    for &(center, radius) in &areas {
        for (x, y) in (-radius..=radius).flat_map(|y| (-radius..=radius).map(move |x| (x, y))) {
            let at = ChunkPos::new(center.x.saturating_add(x), center.y.saturating_add(y));
            if !loaded.contains_key(&at) {
                missing.push((x * x + y * y, at));
            }
        }
    }
    let were_all_loaded = *all_loaded;
    *all_loaded = !areas.is_empty() && missing.is_empty();
    let changed = !news.is_empty() || were_all_loaded != *all_loaded;

    // Nearest first. The position decides a tie, so that the order is always the same.
    missing.sort_unstable();
    if let Some((world, grid)) = &*source {
        let pool = AsyncComputeTaskPool::get_or_init(TaskPool::new);
        for (_, at) in missing {
            if tasks.len() >= *in_flight {
                break;
            }
            tasks.entry(at).or_insert_with(|| {
                let (world, grid) = (world.clone(), *grid);
                pool.spawn(async move { world.generate(at, &grid) })
            });
        }
    }

    if changed {
        chunks.set_changed();
    }
    messages.write_batch(news);
}
