use crate::{Id, QuestDef, QuestDefs};

/// The quests one character is on, and the ones they completed or failed.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Quests<Q: Id, G: Id> {
    active: Vec<ActiveQuest<Q, G>>,
    completed: Vec<Q>,
    /// Saves from before 0.2 don't have it.
    #[cfg_attr(feature = "serde", serde(default = "Vec::new"))]
    failed: Vec<Q>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
struct ActiveQuest<Q, G> {
    id: Q,
    /// Only the goals that have moved. The definition knows the others.
    progress: Vec<(G, f32)>,
}

/// How far a goal has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    /// How much is done, from 0 up to the target.
    pub value: f32,
    /// How much is enough.
    pub target: f32,
}

impl Progress {
    /// How far it has come, from 0 to 1, as a progress bar wants it.
    #[must_use]
    pub fn fraction(self) -> f32 {
        self.value / self.target
    }

    /// Whether the target is met.
    #[must_use]
    pub fn is_done(self) -> bool {
        self.value >= self.target
    }
}

/// One thing that happened to a quest.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestReport<Q, G> {
    /// The quest.
    pub id: Q,
    /// What happened.
    pub kind: QuestReportKind<G>,
}

/// What can happen to a quest. Each one that is started ends once at most: it is completed, failed
/// or abandoned.
#[derive(Clone, Debug, PartialEq)]
pub enum QuestReportKind<G> {
    /// It is active now, with nothing done.
    Started,
    /// This goal moved, and has come this far.
    Progressed(G, Progress),
    /// This goal met its target.
    GoalDone(G),
    /// All of its goals are done, or [`Quests::complete`] said so.
    Completed,
    /// It was lost: [`Quests::fail`] said so.
    Failed,
    /// It was given up, or the game no longer defines it.
    Abandoned,
    /// That it was completed or failed doesn't count any more, so it can be started again.
    Forgotten,
}

// Derived, this would ask for a default id.
impl<Q: Id, G: Id> Default for Quests<Q, G> {
    fn default() -> Self {
        Self {
            active: Vec::new(),
            completed: Vec::new(),
            failed: Vec::new(),
        }
    }
}

impl<Q: Id, G: Id> Quests<Q, G> {
    /// Starts a quest from zero. `None` means that nothing changed: it is active, completed or
    /// failed already, or `defs` doesn't have it.
    #[must_use]
    pub fn start(&mut self, defs: &QuestDefs<Q, G>, id: Q) -> Option<QuestReport<Q, G>> {
        defs.get(&id)?;
        if self.is_active(&id) || self.is_completed(&id) || self.is_failed(&id) {
            return None;
        }

        self.active.push(ActiveQuest {
            id: id.clone(),
            progress: Vec::new(),
        });
        Some(QuestReport {
            id,
            kind: QuestReportKind::Started,
        })
    }

    /// Starts every quest that is neither active, completed nor failed, in the order of their ids.
    /// For achievements: call it on new ones, and on loaded ones for those added since.
    #[must_use]
    pub fn start_all(&mut self, defs: &QuestDefs<Q, G>) -> Vec<QuestReport<Q, G>> {
        defs.iter()
            .filter_map(|(id, _)| self.start(defs, id.clone()))
            .collect()
    }

    /// Gives up an active quest and forgets its progress. `None` if it isn't active.
    #[must_use]
    pub fn abandon(&mut self, id: &Q) -> Option<QuestReport<Q, G>> {
        self.end(id, QuestReportKind::Abandoned)
    }

    /// Completes an active quest, whatever is left to do. `None` if it isn't active.
    #[must_use]
    pub fn complete(&mut self, id: &Q) -> Option<QuestReport<Q, G>> {
        let report = self.end(id, QuestReportKind::Completed)?;
        self.completed.push(id.clone());
        Some(report)
    }

    /// Loses an active quest: who had to be protected is dead, or the time is up. `None` if it isn't
    /// active.
    #[must_use]
    pub fn fail(&mut self, id: &Q) -> Option<QuestReport<Q, G>> {
        let report = self.end(id, QuestReportKind::Failed)?;
        self.failed.push(id.clone());
        Some(report)
    }

    /// Forgets that a quest was completed or failed, so that it can be started again, from zero.
    /// `None` if it was neither.
    #[must_use]
    pub fn forget(&mut self, id: &Q) -> Option<QuestReport<Q, G>> {
        let ended = self.is_completed(id) || self.is_failed(id);
        self.completed.retain(|other| other != id);
        self.failed.retain(|other| other != id);
        ended.then(|| QuestReport {
            id: id.clone(),
            kind: QuestReportKind::Forgotten,
        })
    }

    /// Adds to a goal in every active quest that has it. An amount of 0 or less adds nothing.
    #[must_use]
    pub fn count(
        &mut self,
        defs: &QuestDefs<Q, G>,
        goal: &G,
        amount: f32,
    ) -> Vec<QuestReport<Q, G>> {
        self.advance(defs, goal, |value| value + amount.max(0.0))
    }

    /// Raises a goal to a value in every active quest that has it. Does nothing where it has come
    /// further already.
    #[must_use]
    pub fn reach(
        &mut self,
        defs: &QuestDefs<Q, G>,
        goal: &G,
        value: f32,
    ) -> Vec<QuestReport<Q, G>> {
        self.advance(defs, goal, |before| before.max(value))
    }

    /// Ends the quests that a change of the definitions leaves with nothing to do. One whose goals
    /// are all done is completed, and one that `defs` doesn't have is abandoned. The plugin does
    /// this by itself.
    #[must_use]
    pub fn settle(&mut self, defs: &QuestDefs<Q, G>) -> Vec<QuestReport<Q, G>> {
        let mut reports = Vec::new();
        self.active.retain(|quest| {
            let kind = match defs.get(&quest.id) {
                Some(def) if !quest.is_done(def) => return true,
                Some(_) => {
                    self.completed.push(quest.id.clone());
                    QuestReportKind::Completed
                }
                None => QuestReportKind::Abandoned,
            };
            reports.push(quest.report(kind));
            false
        });
        reports
    }

    /// Whether a quest was started and hasn't ended.
    #[must_use]
    pub fn is_active(&self, id: &Q) -> bool {
        self.find(id).is_some()
    }

    /// Whether a quest was completed, and not forgotten since.
    #[must_use]
    pub fn is_completed(&self, id: &Q) -> bool {
        self.completed.contains(id)
    }

    /// Whether a quest was failed, and not forgotten since.
    #[must_use]
    pub fn is_failed(&self, id: &Q) -> bool {
        self.failed.contains(id)
    }

    /// Every active quest, in the order they were started.
    pub fn active(&self) -> impl Iterator<Item = &Q> {
        self.active.iter().map(|quest| &quest.id)
    }

    /// Every completed quest, in the order they were completed.
    pub fn completed(&self) -> impl Iterator<Item = &Q> {
        self.completed.iter()
    }

    /// Every failed quest, in the order they were failed.
    pub fn failed(&self) -> impl Iterator<Item = &Q> {
        self.failed.iter()
    }

    /// How far one goal of a quest has come, as [`Quests::progress`] has it. `None` if `defs` doesn't
    /// have the quest, or the quest doesn't have the goal.
    #[must_use]
    pub fn progress_of(&self, defs: &QuestDefs<Q, G>, id: &Q, goal: &G) -> Option<Progress> {
        let mut progress = self.progress(defs, id);
        progress.find_map(|(other, progress)| (other == goal).then_some(progress))
    }

    /// How far each goal of a quest has come, in the order of its definition. All are done for a
    /// completed quest, and at 0 for one that isn't active.
    pub fn progress<'a>(
        &'a self,
        defs: &'a QuestDefs<Q, G>,
        id: &Q,
    ) -> impl Iterator<Item = (&'a G, Progress)> + use<'a, Q, G> {
        let completed = self.is_completed(id);
        let active = self.find(id);
        defs.get(id)
            .into_iter()
            .flat_map(QuestDef::goals)
            .map(move |(goal, target)| {
                let value = match active {
                    _ if completed => target,
                    Some(quest) => quest.value(goal).min(target),
                    None => 0.0,
                };
                (goal, Progress { value, target })
            })
    }

    fn find(&self, id: &Q) -> Option<&ActiveQuest<Q, G>> {
        self.active.iter().find(|quest| quest.id == *id)
    }

    fn end(&mut self, id: &Q, kind: QuestReportKind<G>) -> Option<QuestReport<Q, G>> {
        let index = self.active.iter().position(|quest| quest.id == *id)?;
        Some(self.active.remove(index).report(kind))
    }

    fn advance(
        &mut self,
        defs: &QuestDefs<Q, G>,
        goal: &G,
        next: impl Fn(f32) -> f32,
    ) -> Vec<QuestReport<Q, G>> {
        let mut reports = Vec::new();
        self.active.retain_mut(|quest| {
            let completed = defs
                .get(&quest.id)
                .is_some_and(|def| quest.advance(def, goal, &next, &mut reports));
            if completed {
                self.completed.push(quest.id.clone());
            }
            !completed
        });
        reports
    }
}

impl<Q: Id, G: Id> ActiveQuest<Q, G> {
    /// Whether that completed the quest.
    fn advance(
        &mut self,
        def: &QuestDef<G>,
        goal: &G,
        next: impl Fn(f32) -> f32,
        reports: &mut Vec<QuestReport<Q, G>>,
    ) -> bool {
        let Some(target) = def.target(goal) else {
            return false;
        };
        let before = self.value(goal);
        let value = next(before).min(target);
        // Less than before is where a target was lowered since.
        if value <= before {
            return false;
        }

        self.set(goal, value);
        let progress = Progress { value, target };
        reports.push(self.report(QuestReportKind::Progressed(goal.clone(), progress)));
        if progress.is_done() {
            reports.push(self.report(QuestReportKind::GoalDone(goal.clone())));
        }
        let completed = self.is_done(def);
        if completed {
            reports.push(self.report(QuestReportKind::Completed));
        }
        completed
    }

    /// What was saved may be anything, so this is never negative and always a number.
    fn value(&self, goal: &G) -> f32 {
        self.progress
            .iter()
            .find(|(other, _)| other == goal)
            .map_or(0.0, |(_, value)| value.max(0.0))
    }

    fn set(&mut self, goal: &G, value: f32) {
        match self.progress.iter_mut().find(|(other, _)| other == goal) {
            Some((_, old)) => *old = value,
            None => self.progress.push((goal.clone(), value)),
        }
    }

    fn is_done(&self, def: &QuestDef<G>) -> bool {
        def.goals().all(|(goal, target)| self.value(goal) >= target)
    }

    fn report(&self, kind: QuestReportKind<G>) -> QuestReport<Q, G> {
        QuestReport {
            id: self.id.clone(),
            kind,
        }
    }
}
