use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;

use crate::{Id, QuestDefs, QuestReport, Quests};

/// Announces what happens to the quests of every entity, and ends the ones that a loaded game or
/// new definitions leave with nothing to do.
///
/// Add one for each pair of quest and goal the game uses.
pub struct QuestsPlugin<Q: Id, G: Id> {
    defs: Option<QuestDefs<Q, G>>,
}

impl<Q: Id, G: Id> QuestsPlugin<Q, G> {
    /// Makes the definitions a resource, for [`QuestsMut`] and for a quest log.
    #[must_use]
    pub fn new(defs: QuestDefs<Q, G>) -> Self {
        Self { defs: Some(defs) }
    }

    /// Waits until the game inserts the [`QuestDefs`], as when they are read from a file. Until then
    /// no quest changes, and a loaded one stays as it is.
    #[must_use]
    pub fn without_defs() -> Self {
        Self { defs: None }
    }
}

impl<Q: Id, G: Id> Plugin for QuestsPlugin<Q, G> {
    fn build(&self, app: &mut App) {
        if let Some(defs) = &self.defs {
            app.insert_resource(defs.clone());
        }
        app.add_message::<QuestMessage<Q, G>>()
            .add_systems(FixedUpdate, settle::<Q, G>.in_set(QuestsSystems));
    }
}

/// Where quests end that are out of step with their definitions, in `FixedUpdate`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QuestsSystems;

/// Something happened to a quest of an entity. The entity may be gone by the time this is read.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct QuestMessage<Q: Id, G: Id> {
    /// Who has the quest.
    pub entity: Entity,
    /// What happened.
    pub report: QuestReport<Q, G>,
}

/// Changes quests and announces it, for any system.
///
/// A change made straight to the [`Quests`] component works too, but only its caller knows.
#[derive(SystemParam)]
pub struct QuestsMut<'w, 's, Q: Id, G: Id> {
    defs: Option<Res<'w, QuestDefs<Q, G>>>,
    quests: Query<'w, 's, (Entity, &'static mut Quests<Q, G>)>,
    messages: MessageWriter<'w, QuestMessage<Q, G>>,
}

impl<Q: Id, G: Id> QuestsMut<'_, '_, Q, G> {
    /// Starts a quest from zero. Returns whether it did: not if it is active, completed or failed
    /// already.
    pub fn start(&mut self, entity: Entity, id: Q) -> bool {
        let defs = self.defs.as_deref();
        if defs.is_some_and(|defs| defs.get(&id).is_none()) {
            log::error!("no QuestDef for {id:?}, so it was not started");
            return false;
        }
        self.change(entity, |quests, defs| quests.start(defs, id))
    }

    /// Gives up a quest and forgets its progress. Returns whether it was active.
    pub fn abandon(&mut self, entity: Entity, id: &Q) -> bool {
        self.change(entity, |quests, _| quests.abandon(id))
    }

    /// Loses an active quest. Returns whether it did.
    pub fn fail(&mut self, entity: Entity, id: &Q) -> bool {
        self.change(entity, |quests, _| quests.fail(id))
    }

    /// Forgets that a quest was completed or failed, so that it can be started again. Returns whether
    /// it did.
    pub fn forget(&mut self, entity: Entity, id: &Q) -> bool {
        self.change(entity, |quests, _| quests.forget(id))
    }

    /// Adds to a goal in every active quest that has it. Returns whether any moved.
    pub fn count(&mut self, entity: Entity, goal: &G, amount: f32) -> bool {
        self.change(entity, |quests, defs| quests.count(defs, goal, amount))
    }

    /// Raises a goal to a value in every active quest that has it. Returns whether any moved.
    pub fn reach(&mut self, entity: Entity, goal: &G, value: f32) -> bool {
        self.change(entity, |quests, defs| quests.reach(defs, goal, value))
    }

    /// Does anything else [`Quests`] can do, and announces what that reports. Returns whether
    /// there was anything to announce. Does nothing to an entity that has no quests component.
    pub fn change<R>(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut Quests<Q, G>, &QuestDefs<Q, G>) -> R,
    ) -> bool
    where
        R: IntoIterator<Item = QuestReport<Q, G>>,
    {
        let Some(defs) = self.defs.as_deref() else {
            log::error!("there are no QuestDefs yet, so no quest was changed");
            return false;
        };
        let Ok((_, quests)) = self.quests.get_mut(entity) else {
            return false;
        };
        announce(entity, quests, defs, &mut self.messages, change)
    }

    /// The quests of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Quests<Q, G>> {
        self.quests.get(entity).ok().map(|(_, quests)| quests)
    }
}

fn settle<Q: Id, G: Id>(mut all: QuestsMut<Q, G>) {
    let Some(defs) = all.defs.as_deref() else {
        return;
    };
    for (entity, quests) in &mut all.quests {
        announce(entity, quests, defs, &mut all.messages, Quests::settle);
    }
}

fn announce<Q: Id, G: Id, R>(
    entity: Entity,
    mut quests: Mut<Quests<Q, G>>,
    defs: &QuestDefs<Q, G>,
    messages: &mut MessageWriter<QuestMessage<Q, G>>,
    change: impl FnOnce(&mut Quests<Q, G>, &QuestDefs<Q, G>) -> R,
) -> bool
where
    R: IntoIterator<Item = QuestReport<Q, G>>,
{
    // A goal that didn't move is no change, or `Changed<Quests>` would be true all the time.
    let reports = change(quests.bypass_change_detection(), defs);
    let mut changed = false;
    for report in reports {
        changed = true;
        messages.write(QuestMessage { entity, report });
    }
    if changed {
        quests.set_changed();
    }
    changed
}
