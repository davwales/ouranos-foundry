use core::marker::PhantomData;
use std::collections::BTreeSet;

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{InternedScheduleLabel, ScheduleLabel};
use bevy_ecs::system::SystemParam;
use bevy_time::Time;
use glam::IVec2;

use crate::{Key, Pathfinder, WalkReport, Walker, advance, key};

/// The ground that is walked on: a resource of the game's own. As long as there is none, nobody
/// walks.
pub trait GridMap: Resource {
    /// What a cell costs to walk into, compared with others: 1 for a floor and 3 for mud, or `None`
    /// where nobody can walk. 0 counts as 1. It decides which path is found, not how fast anyone
    /// walks it.
    fn cost(&self, cell: IVec2) -> Option<u32>;
}

/// Moves every [`Walker`] on, and announces what happens to them.
pub struct GridPlugin<M: GridMap> {
    finder: Pathfinder,
    schedule: InternedScheduleLabel,
    map: PhantomData<fn() -> M>,
}

impl<M: GridMap> GridPlugin<M> {
    /// Walks in `FixedUpdate`. Makes the pathfinder a resource, for [`WalkerMut::go_to`].
    #[must_use]
    pub fn new(finder: Pathfinder) -> Self {
        Self {
            finder,
            schedule: FixedUpdate.intern(),
            map: PhantomData,
        }
    }

    /// Walks in another schedule, by that schedule's `Time`.
    #[must_use]
    pub fn in_schedule(mut self, schedule: impl ScheduleLabel) -> Self {
        self.schedule = schedule.intern();
        self
    }
}

impl<M: GridMap> Plugin for GridPlugin<M> {
    fn build(&self, app: &mut App) {
        app.register_type::<Walker>()
            .insert_resource(self.finder)
            .add_message::<WalkMessage>()
            .add_systems(self.schedule, walk::<M>.in_set(GridSystems));
    }
}

/// Where everyone walks. Systems that steer run before it, and those that react to a step after it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GridSystems;

/// Something happened to the walker of an entity. The entity may be gone by the time this is read.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkMessage {
    /// Who walks.
    pub entity: Entity,
    /// What happened.
    pub report: WalkReport,
}

/// Sends walkers somewhere, and knows who is where.
///
/// It announces nothing: what comes of it is announced when they walk. So a system can have this and
/// read [`WalkMessage`] too.
#[derive(SystemParam)]
pub struct WalkerMut<'w, 's, M: GridMap> {
    map: Option<Res<'w, M>>,
    finder: Res<'w, Pathfinder>,
    walkers: Query<'w, 's, (Entity, &'static mut Walker)>,
}

impl<M: GridMap> WalkerMut<'_, '_, M> {
    /// Finds a path to a cell and walks it, in place of the path it had. Returns whether there is
    /// one. If not, or if the entity is gone or no walker, nothing changes.
    ///
    /// It goes around everyone who is in the way now. If that is impossible, it takes the path it
    /// would have without them, for they may be gone by then. The last cell may be taken too: then it
    /// walks up to it, and is blocked there.
    pub fn go_to(&mut self, entity: Entity, cell: IVec2) -> bool {
        let (Some(map), Ok((_, walker))) = (&self.map, self.walkers.get(entity)) else {
            return false;
        };
        let from = walker.cell();
        let mut taken = self.taken();
        taken.remove(&key(cell));
        let around = |cell| map.cost(cell).filter(|_| !taken.contains(&key(cell)));

        let path = self.finder.find(from, cell, around);
        let path = path.or_else(|| self.finder.find(from, cell, |cell| map.cost(cell)));
        let (Some(path), Ok((_, mut walker))) = (path, self.walkers.get_mut(entity)) else {
            return false;
        };
        walker.walk(path);
        true
    }

    /// Every free cell that a walker can get to with so many points, and the points it takes, around
    /// everyone who is in the way now. See [`Pathfinder::reachable`].
    #[must_use]
    pub fn reachable(&self, entity: Entity, points: f32) -> Vec<(IVec2, f32)> {
        let (Some(map), Some(walker)) = (&self.map, self.get(entity)) else {
            return Vec::new();
        };
        let taken = self.taken();
        let around = |cell| map.cost(cell).filter(|_| !taken.contains(&key(cell)));
        self.finder.reachable(walker.cell(), points, around)
    }

    /// Whether one can walk into a cell: there is ground, and nobody is in it.
    #[must_use]
    pub fn is_free(&self, cell: IVec2) -> bool {
        let map = self.map.as_ref();
        map.is_some_and(|map| map.cost(cell).is_some()) && self.at(cell).is_none()
    }

    /// Who is in a cell, or on the way into it. One of them, if several were placed there.
    #[must_use]
    pub fn at(&self, cell: IVec2) -> Option<Entity> {
        let mut walkers = self.walkers.iter();
        walkers
            .find(|(_, walker)| walker.cell() == cell)
            .map(|(entity, _)| entity)
    }

    /// The walker of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Walker> {
        self.walkers.get(entity).ok().map(|(_, walker)| walker)
    }

    /// The walker of an entity, to give it a path, stop it, or place it somewhere.
    #[must_use]
    pub fn get_mut(&mut self, entity: Entity) -> Option<Mut<'_, Walker>> {
        self.walkers.get_mut(entity).ok().map(|(_, walker)| walker)
    }

    /// The cells that somebody is in.
    fn taken(&self) -> BTreeSet<Key> {
        let walkers = self.walkers.iter();
        walkers.map(|(_, walker)| key(walker.cell())).collect()
    }
}

fn walk<M: GridMap>(
    time: Res<Time>,
    map: Option<Res<M>>,
    mut walkers: Query<(Entity, &mut Walker)>,
    mut messages: MessageWriter<WalkMessage>,
) {
    let dt = map.as_ref().map_or(0.0, |_| time.delta_secs_f64());
    let is_open = |cell| map.as_ref().is_some_and(|map| map.cost(cell).is_some());
    let mut walkers: Vec<_> = walkers.iter_mut().collect();
    // Getting closer to a cell is no change, or `Changed<Walker>` would be true all the time.
    let all = walkers
        .iter_mut()
        .map(|(_, walker)| walker.bypass_change_detection());
    for (index, report) in advance(all, dt, is_open) {
        if let Some((entity, walker)) = walkers.get_mut(index) {
            walker.set_changed();
            messages.write(WalkMessage {
                entity: *entity,
                report,
            });
        }
    }
}
