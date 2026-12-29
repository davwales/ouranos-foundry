use core::marker::PhantomData;

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{InternedScheduleLabel, ScheduleLabel};
use bevy_ecs::system::SystemParam;
use bevy_time::Time;

use crate::{
    Abilities, AbilityDefs, AbilityId, AbilityReport, AbilityReportKind, GrantedAbility, Refusal,
    SlotId,
};

/// Moves the cooldowns and holds of every entity on, and announces what comes back.
///
/// Add one for each pair of ability and slot the game uses.
pub struct AbilitiesPlugin<K: AbilityId, S = ()> {
    defs: Option<AbilityDefs<K>>,
    schedule: Option<InternedScheduleLabel>,
    slot: PhantomData<fn() -> S>,
}

impl<K: AbilityId, S> AbilitiesPlugin<K, S> {
    /// Counts in `FixedUpdate`.
    #[must_use]
    pub fn new(defs: AbilityDefs<K>) -> Self {
        Self {
            defs: Some(defs),
            ..Self::without_defs()
        }
    }

    /// Waits until the game inserts the [`AbilityDefs`], as when they are read from a file. Until
    /// then no ability changes, and a loaded one stays as it is.
    #[must_use]
    pub fn without_defs() -> Self {
        Self {
            defs: None,
            schedule: Some(FixedUpdate.intern()),
            slot: PhantomData,
        }
    }

    /// Counts in another schedule, by that schedule's `Time`.
    #[must_use]
    pub fn in_schedule(mut self, schedule: impl ScheduleLabel) -> Self {
        self.schedule = Some(schedule.intern());
        self
    }

    /// Never counts. The game does, with [`AbilitiesMut::change`], as a turn passes.
    #[must_use]
    pub fn manual(mut self) -> Self {
        self.schedule = None;
        self
    }
}

impl<K: AbilityId, S: SlotId> Plugin for AbilitiesPlugin<K, S> {
    fn build(&self, app: &mut App) {
        if let Some(defs) = &self.defs {
            app.insert_resource(defs.clone());
        }
        app.add_message::<AbilityMessage<K>>();
        if let Some(schedule) = self.schedule {
            app.add_systems(schedule, advance::<K, S>.in_set(AbilitiesSystems));
        }
    }
}

/// Where cooldowns and holds move on. The system that calls [`AbilitiesMut::pay_holds`] runs after
/// it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AbilitiesSystems;

/// Something happened to an ability of an entity. The entity may be gone by the time this is read.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct AbilityMessage<K: AbilityId> {
    /// Whose ability it is.
    pub entity: Entity,
    /// What happened.
    pub report: AbilityReport<K>,
}

/// Uses and changes abilities and announces it, for any system.
///
/// A change made straight to the [`Abilities`] component works too, but only its caller knows.
#[derive(SystemParam)]
pub struct AbilitiesMut<'w, 's, K: AbilityId, S: SlotId = ()> {
    defs: Option<Res<'w, AbilityDefs<K>>>,
    abilities: Query<'w, 's, (Entity, &'static mut Abilities<K, S>)>,
    messages: MessageWriter<'w, AbilityMessage<K>>,
}

impl<K: AbilityId, S: SlotId> AbilitiesMut<'_, '_, K, S> {
    /// Uses an ability, or starts to hold it, see [`Abilities::activate`]. `pay` gets the cost and
    /// returns whether it was paid.
    ///
    /// # Errors
    ///
    /// When the ability can't be used now. That is for the caller alone, and not announced.
    pub fn activate(
        &mut self,
        entity: Entity,
        id: &K,
        pay: impl FnOnce(f32) -> bool,
    ) -> Result<(), Refusal> {
        if self.lacks(id) {
            log::error!("no AbilityDef for {id:?}, so it was not activated");
        }
        let mut answer = Err(Refusal::Unknown);
        self.change(entity, |abilities, defs| {
            let report = abilities.activate(defs, id, pay);
            answer = report.as_ref().map(|_| ()).map_err(|refusal| *refusal);
            report
        });
        answer
    }

    /// Lets go of an ability, see [`Abilities::release`]. Returns whether that activated it. Does
    /// nothing to one that isn't being held.
    pub fn release(&mut self, entity: Entity, id: &K, pay: impl FnOnce(f32) -> bool) -> bool {
        let mut is_activated = false;
        self.change(entity, |abilities, defs| {
            let report = abilities.release(defs, id, pay);
            is_activated = report
                .as_ref()
                .is_some_and(|report| matches!(report.kind, AbilityReportKind::Activated { .. }));
            report
        });
        is_activated
    }

    /// Collects what drained holds cost, see [`Abilities::pay_holds`]. Call it after
    /// [`AbilitiesSystems`]. Returns whether it ended a hold.
    pub fn pay_holds(
        &mut self,
        entity: Entity,
        pay: impl FnMut(&GrantedAbility<K, S>, f32) -> bool,
    ) -> bool {
        self.change(entity, |abilities, defs| abilities.pay_holds(defs, pay))
    }

    /// Adds an ability with all its charges. Returns whether it is new.
    pub fn grant(&mut self, entity: Entity, id: K) -> bool {
        if self.lacks(&id) {
            log::error!("no AbilityDef for {id:?}, so it was not granted");
            return false;
        }
        self.change(entity, |abilities, defs| abilities.grant(defs, id))
    }

    /// Does anything else [`Abilities`] can do, and announces what that reports. Returns whether
    /// there was anything to announce. Does nothing to an entity that has no abilities component.
    pub fn change<R>(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut Abilities<K, S>, &AbilityDefs<K>) -> R,
    ) -> bool
    where
        R: IntoIterator<Item = AbilityReport<K>>,
    {
        let Some(defs) = self.defs.as_deref() else {
            log::error!("there are no AbilityDefs yet, so no ability was changed");
            return false;
        };
        let Ok((_, abilities)) = self.abilities.get_mut(entity) else {
            return false;
        };
        announce(entity, abilities, defs, &mut self.messages, change)
    }

    /// The abilities of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Abilities<K, S>> {
        self.abilities
            .get(entity)
            .ok()
            .map(|(_, abilities)| abilities)
    }

    /// Which ability is in a slot, copied so that you can go on and activate it.
    #[must_use]
    pub fn in_slot(&self, entity: Entity, slot: &S) -> Option<K> {
        let ability = self.get(entity)?.in_slot(slot)?;
        Some(ability.id().clone())
    }

    /// Not when there are no definitions at all, which `change` logs.
    fn lacks(&self, id: &K) -> bool {
        let defs = self.defs.as_deref();
        defs.is_some_and(|defs| defs.get(id).is_none())
    }
}

fn advance<K: AbilityId, S: SlotId>(time: Res<Time>, mut all: AbilitiesMut<K, S>) {
    let Some(defs) = all.defs.as_deref() else {
        return;
    };
    let dt = time.delta_secs_f64();
    for (entity, abilities) in &mut all.abilities {
        announce(
            entity,
            abilities,
            defs,
            &mut all.messages,
            |abilities, defs| abilities.advance(defs, dt),
        );
    }
}

fn announce<K: AbilityId, S: SlotId, R>(
    entity: Entity,
    mut abilities: Mut<Abilities<K, S>>,
    defs: &AbilityDefs<K>,
    messages: &mut MessageWriter<AbilityMessage<K>>,
    change: impl FnOnce(&mut Abilities<K, S>, &AbilityDefs<K>) -> R,
) -> bool
where
    R: IntoIterator<Item = AbilityReport<K>>,
{
    // A countdown alone is no change, or `Changed<Abilities>` would be true all the time.
    let reports = change(abilities.bypass_change_detection(), defs);
    let mut changed = false;
    for report in reports {
        changed = true;
        messages.write(AbilityMessage { entity, report });
    }
    if changed {
        abilities.set_changed();
    }
    changed
}
