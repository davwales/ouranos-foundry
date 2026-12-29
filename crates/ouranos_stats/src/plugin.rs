use bevy_app::{App, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;

use crate::{Modifier, StatDefs, StatId, StatReport, StatSource, Stats};

/// Makes [`StatsMut`] work for one kind of id. It adds no systems: stats change only when the
/// game changes them.
pub struct StatsPlugin<K: StatId> {
    defs: Option<StatDefs<K>>,
}

impl<K: StatId> StatsPlugin<K> {
    /// Takes the definitions, and makes them a resource.
    #[must_use]
    pub fn new(defs: StatDefs<K>) -> Self {
        Self { defs: Some(defs) }
    }

    /// Waits until the game inserts the [`StatDefs`], as when they are read from a file. Until then
    /// no stat changes.
    #[must_use]
    pub fn without_defs() -> Self {
        Self { defs: None }
    }
}

impl<K: StatId> Plugin for StatsPlugin<K> {
    fn build(&self, app: &mut App) {
        if let Some(defs) = &self.defs {
            app.insert_resource(defs.clone());
        }
        app.add_message::<StatMessage<K>>();
    }
}

/// The final value of a stat of an entity moved. The entity may be gone by the time this is read,
/// and the stat may have moved again.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct StatMessage<K: StatId> {
    /// Whose stat it is.
    pub entity: Entity,
    /// Which stat, and how it moved.
    pub report: StatReport<K>,
}

/// Changes stats and announces it, for any system.
///
/// A change made straight to the [`Stats`] component works too, but nobody is told.
#[derive(SystemParam)]
pub struct StatsMut<'w, 's, K: StatId, S: StatSource> {
    defs: Option<Res<'w, StatDefs<K>>>,
    stats: Query<'w, 's, &'static mut Stats<K, S>>,
    messages: MessageWriter<'w, StatMessage<K>>,
}

impl<K: StatId, S: StatSource> StatsMut<'_, '_, K, S> {
    /// Gives a stat a base of its own, as a level-up does. Returns whether its value moved.
    pub fn set_base(&mut self, entity: Entity, stat: K, base: f32) -> bool {
        if !base.is_finite() {
            log::error!("{base} can't be the base of {stat:?}, so it was ignored");
        }
        self.change(entity, |stats, _| stats.set_base(stat, base))
    }

    /// Makes these the modifiers this source gives, in place of any it gave before. Returns
    /// whether any value moved.
    pub fn set_modifiers(
        &mut self,
        entity: Entity,
        source: S,
        modifiers: impl IntoIterator<Item = Modifier<K>>,
    ) -> bool {
        let modifiers = modifiers.into_iter().inspect(|modifier| {
            if !modifier.is_finite() {
                log::error!("{modifier:?} is not a finite number, so it was left out");
            }
        });
        self.change(entity, |stats, _| stats.set_modifiers(source, modifiers))
    }

    /// Takes away everything this source gives. Returns whether any value moved.
    pub fn remove_modifiers(&mut self, entity: Entity, source: &S) -> bool {
        self.change(entity, |stats, _| stats.remove_modifiers(source))
    }

    /// Makes any number of changes, and announces each stat whose final value moved, once.
    /// Returns whether any did. Does nothing to an entity that has no stats component.
    pub fn change(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut Stats<K, S>, &StatDefs<K>),
    ) -> bool {
        let Some(defs) = self.defs.as_deref() else {
            log::error!("there are no StatDefs yet, so no stat was changed");
            return false;
        };
        let Ok(mut component) = self.stats.get_mut(entity) else {
            return false;
        };
        let stats = component.bypass_change_detection();
        let before = stats.clone();
        change(stats, defs);
        let reports = stats.moved_since(&before, defs);
        // Also when no value moved: a list of modifiers on the screen has to be drawn again.
        if *stats != before {
            component.set_changed();
        }

        let moved = !reports.is_empty();
        let messages = reports.into_iter();
        self.messages
            .write_batch(messages.map(|report| StatMessage { entity, report }));
        moved
    }

    /// The final value of a stat. `None` if the entity has no stats component, or there are no
    /// [`StatDefs`] yet.
    #[must_use]
    pub fn value(&self, entity: Entity, stat: &K) -> Option<f32> {
        let stats = self.get(entity)?;
        Some(stats.value(self.defs.as_deref()?, stat))
    }

    /// The stats of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Stats<K, S>> {
        self.stats.get(entity).ok()
    }
}
