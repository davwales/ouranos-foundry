use bevy_app::{App, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;

use crate::{Reputation, ReputationDefs, ReputationId, ReputationReport, ReputationTier};

/// Makes the rules a resource and [`ReputationMessage`] a message. Nothing here passes with time,
/// so it adds no system.
pub struct ReputationPlugin<K: ReputationId, T: ReputationTier = ()> {
    defs: Option<ReputationDefs<K, T>>,
}

impl<K: ReputationId, T: ReputationTier> ReputationPlugin<K, T> {
    /// The rules can still be added to while the game runs, with [`ReputationDefs::add`].
    #[must_use]
    pub fn new(defs: ReputationDefs<K, T>) -> Self {
        Self { defs: Some(defs) }
    }

    /// Waits until the game inserts the [`ReputationDefs`], as when they are read from a file. Until
    /// then no standing changes.
    #[must_use]
    pub fn without_defs() -> Self {
        Self { defs: None }
    }
}

impl<K: ReputationId, T: ReputationTier> Plugin for ReputationPlugin<K, T> {
    fn build(&self, app: &mut App) {
        if let Some(defs) = &self.defs {
            app.insert_resource(defs.clone());
        }
        app.add_message::<ReputationMessage<K, T>>();
    }
}

/// A standing moved. The entity may be gone by the time this is read.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct ReputationMessage<K: ReputationId, T: ReputationTier = ()> {
    /// Whose standing it is.
    pub entity: Entity,
    /// What moved, from where to where.
    pub report: ReputationReport<K, T>,
}

/// Changes standings and announces it, for any system.
///
/// A change made straight to the [`Reputation`] component works too, but only its caller knows.
#[derive(SystemParam)]
pub struct ReputationMut<'w, 's, K: ReputationId, T: ReputationTier = ()> {
    defs: Option<Res<'w, ReputationDefs<K, T>>>,
    reputations: Query<'w, 's, &'static mut Reputation<K>>,
    messages: MessageWriter<'w, ReputationMessage<K, T>>,
}

impl<K: ReputationId, T: ReputationTier> ReputationMut<'_, '_, K, T> {
    /// Raises an entity's standing with a scope, or lowers it with a negative amount. The rest of
    /// the scope's line shares in it. Returns whether any standing moved.
    pub fn change(&mut self, entity: Entity, id: K, amount: f32) -> bool {
        !self.lacks(&id)
            && self.edit(entity, |reputation, defs| {
                reputation.change(defs, id, amount)
            })
    }

    /// Fixes an entity's standing with a scope, whatever happens on its line. Returns whether the
    /// standing moved.
    pub fn pin(&mut self, entity: Entity, id: K, standing: f32) -> bool {
        !self.lacks(&id)
            && self.edit(entity, |reputation, defs| {
                reputation.pin(defs, id, standing)
            })
    }

    /// Lets go of a pinned scope. Returns whether the standing moved.
    pub fn unpin(&mut self, entity: Entity, id: &K) -> bool {
        self.edit(entity, |reputation, defs| reputation.unpin(defs, id))
    }

    /// The reputation of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Reputation<K>> {
        self.reputations.get(entity).ok()
    }

    /// Not when there are no definitions at all, which `edit` logs.
    fn lacks(&self, id: &K) -> bool {
        let defs = self.defs.as_deref();
        let lacks = defs.is_some_and(|defs| defs.get(id).is_none());
        if lacks {
            log::error!("no ScopeDef for {id:?}, so its standing stays as it is");
        }
        lacks
    }

    fn edit<R>(
        &mut self,
        entity: Entity,
        edit: impl FnOnce(&mut Reputation<K>, &ReputationDefs<K, T>) -> R,
    ) -> bool
    where
        R: IntoIterator<Item = ReputationReport<K, T>>,
    {
        let Some(defs) = self.defs.as_deref() else {
            log::error!("there are no ReputationDefs yet, so no standing was changed");
            return false;
        };
        let Ok(mut reputation) = self.reputations.get_mut(entity) else {
            return false;
        };

        // Not every edit is a change, and one that is recorded behind a pin has no report.
        let mut edited = reputation.clone();
        let reports = edit(&mut edited, defs);
        reputation.set_if_neq(edited);

        let mut moved = false;
        for report in reports {
            moved = true;
            self.messages.write(ReputationMessage { entity, report });
        }
        moved
    }
}
