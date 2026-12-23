use core::fmt;
use std::collections::BTreeMap;
use std::error::Error;

use crate::Id;

/// What has to be done for one quest.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct QuestDef<G> {
    goals: Vec<(G, f32)>,
}

impl<G: Id> QuestDef<G> {
    /// Each goal with its target: how much of it is enough.
    #[must_use]
    pub fn new(goals: impl IntoIterator<Item = (G, f32)>) -> Self {
        Self {
            goals: goals.into_iter().collect(),
        }
    }

    /// Every goal and its target, in the order they were given.
    pub fn goals(&self) -> impl Iterator<Item = (&G, f32)> {
        self.goals.iter().map(|(goal, target)| (goal, *target))
    }

    /// The target of one goal. `None` if the quest doesn't have it.
    #[must_use]
    pub fn target(&self, goal: &G) -> Option<f32> {
        self.goals()
            .find_map(|(other, target)| (other == goal).then_some(target))
    }

    fn check(&self) -> Result<(), BadQuest<G>> {
        if self.goals.is_empty() {
            return Err(BadQuest::NoGoals);
        }
        for (index, (goal, target)) in self.goals().enumerate() {
            if !(target > 0.0 && target.is_finite()) {
                return Err(BadQuest::Target(goal.clone(), target));
            }
            if self.goals().take(index).any(|(other, _)| other == goal) {
                return Err(BadQuest::GoalTwice(goal.clone()));
            }
        }
        Ok(())
    }
}

/// The goals of every quest in the game, by id.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "BTreeMap<Q, QuestDef<G>>",
        bound(deserialize = "Q: Id + serde::Deserialize<'de>, G: Id + serde::Deserialize<'de>")
    )
)]
pub struct QuestDefs<Q: Id, G: Id> {
    defs: BTreeMap<Q, QuestDef<G>>,
}

impl<Q: Id, G: Id> QuestDefs<Q, G> {
    /// Checks and collects the quests.
    ///
    /// # Errors
    ///
    /// When an id comes twice, or a quest has no goals, has one twice, or has a target that isn't
    /// a positive, finite number.
    pub fn new(
        defs: impl IntoIterator<Item = (Q, QuestDef<G>)>,
    ) -> Result<Self, QuestDefsError<Q, G>> {
        let mut checked = BTreeMap::new();
        for (id, def) in defs {
            let problem = def.check().err();
            let twice = checked.insert(id.clone(), def).is_some();
            if let Some(problem) = problem.or(twice.then_some(BadQuest::Twice)) {
                return Err(QuestDefsError { id, problem });
            }
        }

        Ok(Self { defs: checked })
    }

    /// What has to be done for one quest.
    #[must_use]
    pub fn get(&self, id: &Q) -> Option<&QuestDef<G>> {
        self.defs.get(id)
    }

    /// Every quest, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (&Q, &QuestDef<G>)> {
        self.defs.iter()
    }
}

impl<Q: Id, G: Id> TryFrom<BTreeMap<Q, QuestDef<G>>> for QuestDefs<Q, G> {
    type Error = QuestDefsError<Q, G>;

    fn try_from(defs: BTreeMap<Q, QuestDef<G>>) -> Result<Self, Self::Error> {
        Self::new(defs)
    }
}

/// Which quest can't be done as it is defined, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestDefsError<Q, G> {
    /// The quest.
    pub id: Q,
    /// What is wrong with it.
    pub problem: BadQuest<G>,
}

/// What can be wrong with the definition of a quest.
#[derive(Clone, Debug, PartialEq)]
pub enum BadQuest<G> {
    /// There is nothing to do.
    NoGoals,
    /// The target of this goal isn't a positive, finite number.
    Target(G, f32),
    /// It has this goal more than once.
    GoalTwice(G),
    /// There are two quests with this id.
    Twice,
}

impl<Q: fmt::Debug, G: fmt::Debug> fmt::Display for QuestDefsError<Q, G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "quest {:?} ", self.id)?;
        match &self.problem {
            BadQuest::NoGoals => write!(f, "has no goals"),
            BadQuest::Target(goal, target) => write!(f, "can't have {target} of {goal:?} to do"),
            BadQuest::GoalTwice(goal) => write!(f, "has the goal {goal:?} twice"),
            BadQuest::Twice => write!(f, "is defined twice"),
        }
    }
}

impl<Q: fmt::Debug, G: fmt::Debug> Error for QuestDefsError<Q, G> {}
