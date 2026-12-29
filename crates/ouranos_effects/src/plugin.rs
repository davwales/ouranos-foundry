use core::marker::PhantomData;

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{InternedScheduleLabel, ScheduleLabel};
use bevy_ecs::system::SystemParam;
use bevy_time::Time;

use crate::{Apply, EffectDefs, EffectId, EffectReport, Effects};

/// Counts down the effects of every entity, and announces what happens to them.
///
/// Add one for each pair of id and source the game uses.
pub struct EffectsPlugin<K: EffectId, S = ()> {
    defs: Option<EffectDefs<K>>,
    schedule: Option<InternedScheduleLabel>,
    source: PhantomData<fn() -> S>,
}

impl<K: EffectId, S> EffectsPlugin<K, S> {
    /// Counts down in `FixedUpdate`.
    #[must_use]
    pub fn new(defs: EffectDefs<K>) -> Self {
        Self {
            defs: Some(defs),
            ..Self::without_defs()
        }
    }

    /// Waits until the game inserts the [`EffectDefs`], as when they are read from a file. Until
    /// then no effect changes, and a loaded one stays as it is.
    #[must_use]
    pub fn without_defs() -> Self {
        Self {
            defs: None,
            schedule: Some(FixedUpdate.intern()),
            source: PhantomData,
        }
    }

    /// Counts down in another schedule, by that schedule's `Time`.
    #[must_use]
    pub fn in_schedule(mut self, schedule: impl ScheduleLabel) -> Self {
        self.schedule = Some(schedule.intern());
        self
    }

    /// Never counts down. The game does, with [`EffectsMut::change`], as a turn passes.
    #[must_use]
    pub fn manual(mut self) -> Self {
        self.schedule = None;
        self
    }
}

impl<K: EffectId, S: Clone + Send + Sync + 'static> Plugin for EffectsPlugin<K, S> {
    fn build(&self, app: &mut App) {
        if let Some(defs) = &self.defs {
            app.insert_resource(defs.clone());
        }
        app.add_message::<EffectMessage<K, S>>();
        if let Some(schedule) = self.schedule {
            app.add_systems(schedule, advance::<K, S>.in_set(EffectsSystems));
        }
    }
}

/// Where the effects count down. Systems that react to ticks run after it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EffectsSystems;

/// Something happened to an effect on an entity. The entity may be gone by the time this is read.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct EffectMessage<K: EffectId, S: Send + Sync + 'static = ()> {
    /// Who has the effect.
    pub entity: Entity,
    /// What happened.
    pub report: EffectReport<K, S>,
}

/// Changes effects and announces it, for any system.
///
/// A change made straight to the [`Effects`] component works too, but only its caller knows.
#[derive(SystemParam)]
pub struct EffectsMut<'w, 's, K: EffectId, S: Clone + Send + Sync + 'static = ()> {
    defs: Option<Res<'w, EffectDefs<K>>>,
    effects: Query<'w, 's, (Entity, &'static mut Effects<K, S>)>,
    messages: MessageWriter<'w, EffectMessage<K, S>>,
}

impl<K: EffectId, S: Clone + Send + Sync + 'static> EffectsMut<'_, '_, K, S> {
    /// Applies an effect. Returns whether anything changed.
    pub fn apply(&mut self, entity: Entity, effect: impl Into<Apply<K, S>>) -> bool {
        let apply = effect.into();
        let defs = self.defs.as_deref();
        if defs.is_some_and(|defs| defs.get(apply.id()).is_none()) {
            log::error!("no EffectDef for {:?}, so it was not applied", apply.id());
            return false;
        }
        self.change(entity, |effects, defs| effects.apply(defs, apply))
    }

    /// Ends an effect early. Returns whether it was active.
    pub fn remove(&mut self, entity: Entity, id: &K) -> bool {
        self.change(entity, |effects, _| effects.remove(id))
    }

    /// Does anything else [`Effects`] can do, and announces what that reports. Returns whether
    /// there was anything to announce. Does nothing to an entity that has no effects component.
    pub fn change<R>(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut Effects<K, S>, &EffectDefs<K>) -> R,
    ) -> bool
    where
        R: IntoIterator<Item = EffectReport<K, S>>,
    {
        let Some(defs) = self.defs.as_deref() else {
            log::error!("there are no EffectDefs yet, so no effect was changed");
            return false;
        };
        let Ok((_, effects)) = self.effects.get_mut(entity) else {
            return false;
        };
        announce(entity, effects, defs, &mut self.messages, change)
    }

    /// The effects of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Effects<K, S>> {
        self.effects.get(entity).ok().map(|(_, effects)| effects)
    }
}

fn advance<K: EffectId, S: Clone + Send + Sync + 'static>(
    time: Res<Time>,
    mut all: EffectsMut<K, S>,
) {
    let Some(defs) = all.defs.as_deref() else {
        return;
    };
    let dt = time.delta_secs_f64();
    for (entity, effects) in &mut all.effects {
        announce(entity, effects, defs, &mut all.messages, |effects, defs| {
            effects.advance(defs, dt)
        });
    }
}

fn announce<K, S, R>(
    entity: Entity,
    mut effects: Mut<Effects<K, S>>,
    defs: &EffectDefs<K>,
    messages: &mut MessageWriter<EffectMessage<K, S>>,
    change: impl FnOnce(&mut Effects<K, S>, &EffectDefs<K>) -> R,
) -> bool
where
    K: EffectId,
    S: Clone + Send + Sync + 'static,
    R: IntoIterator<Item = EffectReport<K, S>>,
{
    // A countdown alone is no change, or `Changed<Effects>` would be true all the time.
    let reports = change(effects.bypass_change_detection(), defs);
    let mut changed = false;
    for report in reports {
        changed = true;
        messages.write(EffectMessage { entity, report });
    }
    if changed {
        effects.set_changed();
    }
    changed
}
