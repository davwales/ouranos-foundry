use core::marker::PhantomData;

use bevy_app::{App, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;

use crate::{Health, HealthReport};

/// Makes [`HealthMut`] and [`HealthMessage`] work. It runs nothing: health only changes when
/// something changes it.
///
/// `S` is what the game says about who or what caused a change, the same everywhere:
/// `HealthPlugin::<Hit>::default()`.
pub struct HealthPlugin<S = ()> {
    source: PhantomData<fn() -> S>,
}

impl HealthPlugin {
    /// For a game that doesn't say who or what caused a change.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

// Derived, this would ask for a default source.
impl<S> Default for HealthPlugin<S> {
    fn default() -> Self {
        Self {
            source: PhantomData,
        }
    }
}

impl<S: Send + Sync + 'static> Plugin for HealthPlugin<S> {
    fn build(&self, app: &mut App) {
        app.register_type::<Health>()
            .add_message::<HealthMessage<S>>();
    }
}

/// Something happened to the health of an entity. The entity may be gone by the time this is read.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct HealthMessage<S: Send + Sync + 'static = ()> {
    /// Whose health.
    pub entity: Entity,
    /// What happened.
    pub report: HealthReport,
    /// The health right after it.
    pub health: Health,
    /// Who or what caused it, if [`HealthMut::by`] said so.
    pub source: Option<S>,
}

/// Changes health and announces it, for any system. An entity that is gone or has no health is left
/// alone, and the answer is then 0 or false.
///
/// A change made straight to the [`Health`] component works too, but only its caller knows.
#[derive(SystemParam)]
pub struct HealthMut<'w, 's, S: Clone + Send + Sync + 'static = ()> {
    healths: Query<'w, 's, &'static mut Health>,
    messages: MessageWriter<'w, HealthMessage<S>>,
}

impl<'w, 's, S: Clone + Send + Sync + 'static> HealthMut<'w, 's, S> {
    /// Says who or what causes the changes made through what this returns:
    /// `health.by(attacker).damage(target, 12.0)`.
    #[must_use]
    pub fn by(&mut self, source: S) -> HealthMutBy<'_, 'w, 's, S> {
        HealthMutBy {
            health: self,
            source,
        }
    }

    /// Takes health away, unless the entity is dead or invulnerable. Returns how much really came
    /// off: 0 for a hit that did nothing.
    pub fn damage(&mut self, entity: Entity, amount: f32) -> f32 {
        self.change(entity, |health| health.damage(amount))
            .unwrap_or_default()
    }

    /// Gives health back, unless the entity is dead. Returns how much it really gained.
    pub fn heal(&mut self, entity: Entity, amount: f32) -> f32 {
        self.change(entity, |health| health.heal(amount))
            .unwrap_or_default()
    }

    /// Takes all health away, even from the invulnerable. Returns whether the entity was alive.
    pub fn kill(&mut self, entity: Entity) -> bool {
        self.change(entity, Health::kill).unwrap_or_default()
    }

    /// Brings the dead back with this much health. Returns whether it did.
    pub fn revive(&mut self, entity: Entity, health: f32) -> bool {
        self.change(entity, |it| it.revive(health))
            .unwrap_or_default()
    }

    /// Makes the current health this much, whether the entity is alive, dead or invulnerable.
    /// Returns whether anything changed.
    pub fn set(&mut self, entity: Entity, health: f32) -> bool {
        self.change(entity, |it| it.set(health)).unwrap_or_default()
    }

    /// The same as [`set`](Self::set) to the maximum, so it brings back the dead too.
    pub fn reset_to_full(&mut self, entity: Entity) -> bool {
        self.change(entity, Health::reset_to_full)
            .unwrap_or_default()
    }

    /// Changes the maximum, to 1 at least. The current health stays what it is, unless that is
    /// more than the new maximum. Returns whether anything changed.
    pub fn set_max(&mut self, entity: Entity, max: f32) -> bool {
        self.change(entity, |health| health.set_max(max))
            .unwrap_or_default()
    }

    /// Makes [`damage`](Self::damage) do nothing, or work again. Returns whether anything changed.
    /// This is the one change without a message.
    pub fn set_invulnerable(&mut self, entity: Entity, invulnerable: bool) -> bool {
        self.change(entity, |health| health.set_invulnerable(invulnerable))
            .unwrap_or_default()
    }

    /// Does several things as one change, and announces what they come to. Returns what `change`
    /// does, or `None` if the entity has no health.
    pub fn change<R>(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut Health) -> R,
    ) -> Option<R> {
        self.announce(entity, None, change)
    }

    /// The health of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Health> {
        self.healths.get(entity).ok()
    }

    fn announce<R>(
        &mut self,
        entity: Entity,
        source: Option<&S>,
        change: impl FnOnce(&mut Health) -> R,
    ) -> Option<R> {
        let mut health = self.healths.get_mut(entity).ok()?;
        let before = health.clone();
        let result = change(health.bypass_change_detection());
        // A hit that did nothing is no change.
        if *health != before {
            health.set_changed();
        }
        let reports = health.reports_since(&before);
        self.messages
            .write_batch(reports.map(|report| HealthMessage {
                entity,
                report,
                health: health.clone(),
                source: source.cloned(),
            }));
        Some(result)
    }
}

/// A [`HealthMut`] that knows who or what causes its changes. Made with [`HealthMut::by`].
pub struct HealthMutBy<'a, 'w, 's, S: Clone + Send + Sync + 'static> {
    health: &'a mut HealthMut<'w, 's, S>,
    source: S,
}

impl<S: Clone + Send + Sync + 'static> HealthMutBy<'_, '_, '_, S> {
    /// [`HealthMut::damage`], with its source.
    pub fn damage(&mut self, entity: Entity, amount: f32) -> f32 {
        self.change(entity, |health| health.damage(amount))
            .unwrap_or_default()
    }

    /// [`HealthMut::heal`], with its source.
    pub fn heal(&mut self, entity: Entity, amount: f32) -> f32 {
        self.change(entity, |health| health.heal(amount))
            .unwrap_or_default()
    }

    /// [`HealthMut::kill`], with its source.
    pub fn kill(&mut self, entity: Entity) -> bool {
        self.change(entity, Health::kill).unwrap_or_default()
    }

    /// [`HealthMut::revive`], with its source.
    pub fn revive(&mut self, entity: Entity, health: f32) -> bool {
        self.change(entity, |it| it.revive(health))
            .unwrap_or_default()
    }

    /// [`HealthMut::change`], with its source. For everything that has no method here.
    pub fn change<R>(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut Health) -> R,
    ) -> Option<R> {
        self.health.announce(entity, Some(&self.source), change)
    }
}
