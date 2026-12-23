use crate::{EffectDef, EffectDefs, EffectId, Lasts, Stacking};

/// How much of its interval a tick may come early. Frame times add up to just under the interval,
/// and a tick due together with the end has no later frame to come in.
const TICK_TOLERANCE: f64 = 1e-3;

/// The effects active on one character, in the order they were gained.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct Effects<K: EffectId, S: Send + Sync + 'static = ()> {
    active: Vec<ActiveEffect<K, S>>,
}

/// One active effect.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ActiveEffect<K, S = ()> {
    id: K,
    source: Option<S>,
    stacks: u32,
    time: Option<TimeLeft>,
    since_tick: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
struct TimeLeft {
    remaining: f64,
    /// Grows with the time added, so that `remaining / duration` stays between 0 and 1.
    duration: f64,
}

/// What to apply. An id alone will do; the methods add to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Apply<K, S = ()> {
    id: K,
    source: Option<S>,
    duration: Option<f64>,
    stacks: u32,
}

impl<K, S> Apply<K, S> {
    /// Applies the effect as it is defined.
    #[must_use]
    pub fn new(id: K) -> Self {
        Self {
            id,
            source: None,
            duration: None,
            stacks: 1,
        }
    }

    /// Which effect it applies.
    #[must_use]
    pub fn id(&self) -> &K {
        &self.id
    }

    /// Remembers who or what caused it.
    #[must_use]
    pub fn by(mut self, source: S) -> Self {
        self.source = Some(source);
        self
    }

    /// Makes it last this long instead of what its rules say. No use on one without an end.
    #[must_use]
    pub fn lasting(mut self, seconds: f64) -> Self {
        self.duration = Some(sane(seconds));
        self
    }

    /// Starts it with this many stacks, or adds this many to it.
    #[must_use]
    pub fn stacks(mut self, stacks: u32) -> Self {
        self.stacks = stacks.max(1);
        self
    }
}

impl<K, S> From<K> for Apply<K, S> {
    fn from(id: K) -> Self {
        Self::new(id)
    }
}

/// One thing that happened to an effect.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectReport<K, S = ()> {
    /// The effect.
    pub id: K,
    /// What happened.
    pub kind: EffectReportKind,
    /// The stacks it has, or had when it ended.
    pub stacks: u32,
    /// Who or what caused it.
    pub source: Option<S>,
}

/// What can happen to an effect. Each one that is applied ends once, by expiring or by being
/// removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectReportKind {
    /// It wasn't active and now it is.
    Applied,
    /// Its stacks or its time changed.
    Refreshed,
    /// Its tick came round.
    Ticked,
    /// Its time ran out.
    Expired,
    /// Something ended it early.
    Removed,
}

impl EffectReportKind {
    /// Whether the effect is over.
    #[must_use]
    pub fn is_end(self) -> bool {
        matches!(self, Self::Expired | Self::Removed)
    }
}

// Derived, this would ask for a default id.
impl<K: EffectId, S: Send + Sync + 'static> Default for Effects<K, S> {
    fn default() -> Self {
        Self { active: Vec::new() }
    }
}

impl<K: EffectId, S: Clone + Send + Sync + 'static> Effects<K, S> {
    /// Applies an effect, or does what its [`Stacking`] says if it is active already. `None`
    /// means that nothing changed: it is ignored while active, or `defs` doesn't have it.
    #[must_use]
    pub fn apply(
        &mut self,
        defs: &EffectDefs<K>,
        effect: impl Into<Apply<K, S>>,
    ) -> Option<EffectReport<K, S>> {
        let apply = effect.into();
        let def = defs.get(&apply.id)?;
        let duration = match def.lasts {
            Lasts::For(seconds) => Some(apply.duration.unwrap_or(seconds)),
            Lasts::UntilRemoved => None,
        };
        let restarted = duration.map(|duration| TimeLeft {
            remaining: duration,
            duration,
        });

        let Some(effect) = self.active.iter_mut().find(|active| active.id == apply.id) else {
            let effect = ActiveEffect {
                id: apply.id,
                source: apply.source,
                stacks: limit(def, apply.stacks),
                time: restarted,
                since_tick: 0.0,
            };
            let report = effect.report(EffectReportKind::Applied);
            self.active.push(effect);
            return Some(report);
        };

        match def.stacking {
            Stacking::Ignore => return None,
            Stacking::Restart => effect.time = restarted,
            Stacking::AddStack => {
                effect.stacks = limit(def, effect.stacks.saturating_add(apply.stacks));
                effect.time = restarted;
            }
            Stacking::AddTime => match &mut effect.time {
                Some(time) => time.add(duration.unwrap_or(0.0)),
                None => effect.time = restarted,
            },
        }
        effect.source = apply.source;
        Some(effect.report(EffectReportKind::Refreshed))
    }

    /// Ends an effect early. `None` if it isn't active.
    #[must_use]
    pub fn remove(&mut self, id: &K) -> Option<EffectReport<K, S>> {
        self.end(id, EffectReportKind::Removed)
    }

    /// Ends every effect, in the order they were gained.
    #[must_use]
    pub fn clear(&mut self) -> Vec<EffectReport<K, S>> {
        self.active
            .drain(..)
            .map(|effect| effect.report(EffectReportKind::Removed))
            .collect()
    }

    /// Changes how many stacks an active effect has, up to its limit. 0 ends it. The time left
    /// stays as it is. `None` if nothing changed.
    #[must_use]
    pub fn set_stacks(
        &mut self,
        defs: &EffectDefs<K>,
        id: &K,
        stacks: u32,
    ) -> Option<EffectReport<K, S>> {
        if stacks == 0 {
            return self.remove(id);
        }

        let effect = self.find_mut(id)?;
        let stacks = defs.get(id).map_or(stacks, |def| limit(def, stacks));
        if stacks == effect.stacks {
            return None;
        }
        effect.stacks = stacks;
        Some(effect.report(EffectReportKind::Refreshed))
    }

    /// Adds stacks to an active effect, or takes some away. Taking the last one ends it.
    #[must_use]
    pub fn add_stacks(
        &mut self,
        defs: &EffectDefs<K>,
        id: &K,
        change: i32,
    ) -> Option<EffectReport<K, S>> {
        let stacks = self.get(id)?.stacks.saturating_add_signed(change);
        self.set_stacks(defs, id, stacks)
    }

    /// Changes how long an active effect has left. 0 or less ends it. `None` if it isn't active,
    /// or has no end.
    #[must_use]
    pub fn set_remaining(&mut self, id: &K, seconds: f64) -> Option<EffectReport<K, S>> {
        self.change_time(id, |time| {
            time.remaining = sane(seconds);
            time.duration = time.duration.max(time.remaining);
        })
    }

    /// Gives an active effect more time, or less with a negative number. Otherwise the same as
    /// [`set_remaining`](Self::set_remaining).
    #[must_use]
    pub fn add_time(&mut self, id: &K, seconds: f64) -> Option<EffectReport<K, S>> {
        self.change_time(id, |time| time.add(seconds))
    }

    /// Lets time pass, and tells what happened in it, effect by effect. An effect never ticks
    /// after its end, and a tick due at the very end comes before it.
    #[must_use]
    pub fn advance(&mut self, defs: &EffectDefs<K>, dt: f64) -> Vec<EffectReport<K, S>> {
        let mut reports = Vec::new();
        if dt > 0.0 && dt.is_finite() {
            self.active.retain_mut(|effect| {
                let end = match defs.get(&effect.id) {
                    Some(def) => effect.advance(def, dt, &mut reports),
                    None => Some(EffectReportKind::Removed),
                };
                reports.extend(end.map(|kind| effect.report(kind)));
                end.is_none()
            });
        }
        reports
    }

    /// An active effect.
    #[must_use]
    pub fn get(&self, id: &K) -> Option<&ActiveEffect<K, S>> {
        self.active.iter().find(|effect| effect.id == *id)
    }

    /// Whether an effect is active.
    #[must_use]
    pub fn has(&self, id: &K) -> bool {
        self.get(id).is_some()
    }

    /// Every active effect, in the order they were gained.
    pub fn iter(&self) -> impl Iterator<Item = &ActiveEffect<K, S>> {
        self.active.iter()
    }

    /// Whether no effect is active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    fn find_mut(&mut self, id: &K) -> Option<&mut ActiveEffect<K, S>> {
        self.active.iter_mut().find(|effect| effect.id == *id)
    }

    fn change_time(
        &mut self,
        id: &K,
        change: impl FnOnce(&mut TimeLeft),
    ) -> Option<EffectReport<K, S>> {
        let effect = self.find_mut(id)?;
        let time = effect.time.as_mut()?;
        change(time);
        if time.remaining <= 0.0 {
            return self.end(id, EffectReportKind::Expired);
        }
        Some(effect.report(EffectReportKind::Refreshed))
    }

    fn end(&mut self, id: &K, kind: EffectReportKind) -> Option<EffectReport<K, S>> {
        let index = self.active.iter().position(|effect| effect.id == *id)?;
        Some(self.active.remove(index).report(kind))
    }
}

impl<K, S> ActiveEffect<K, S> {
    /// Which effect it is.
    #[must_use]
    pub fn id(&self) -> &K {
        &self.id
    }

    /// Who or what applied it last.
    #[must_use]
    pub fn source(&self) -> Option<&S> {
        self.source.as_ref()
    }

    /// How many stacks it has, at least 1.
    #[must_use]
    pub fn stacks(&self) -> u32 {
        self.stacks
    }

    /// The time it has left. `None` for one without an end.
    #[must_use]
    pub fn remaining(&self) -> Option<f64> {
        self.time.map(|time| time.remaining)
    }

    /// How much of its time is left, from 1 down to 0, as a progress bar wants it. `None` for one
    /// without an end.
    #[must_use]
    pub fn fraction_left(&self) -> Option<f64> {
        self.time
            .map(|time| time.remaining / time.duration.max(f64::MIN_POSITIVE))
    }
}

impl<K: Clone, S: Clone> ActiveEffect<K, S> {
    /// How the effect ended, if it did.
    fn advance(
        &mut self,
        def: &EffectDef,
        dt: f64,
        reports: &mut Vec<EffectReport<K, S>>,
    ) -> Option<EffectReportKind> {
        let mut elapsed = dt;
        if let Some(time) = &mut self.time {
            elapsed = dt.min(time.remaining);
            time.remaining -= elapsed;
        }

        if let Some(interval) = def.tick_every {
            self.since_tick += elapsed;
            while self.since_tick >= interval * (1.0 - TICK_TOLERANCE) {
                self.since_tick -= interval;
                reports.push(self.report(EffectReportKind::Ticked));
            }
        }

        self.remaining()
            .is_some_and(|remaining| remaining <= 0.0)
            .then_some(EffectReportKind::Expired)
    }

    fn report(&self, kind: EffectReportKind) -> EffectReport<K, S> {
        EffectReport {
            id: self.id.clone(),
            kind,
            stacks: self.stacks,
            source: self.source.clone(),
        }
    }
}

impl TimeLeft {
    fn add(&mut self, seconds: f64) {
        self.remaining = sane(self.remaining + seconds);
        self.duration = sane(self.duration + seconds.max(0.0));
    }
}

fn limit(def: &EffectDef, stacks: u32) -> u32 {
    def.max_stacks.map_or(stacks, |most| stacks.min(most))
}

/// A time that can be counted down and saved: not negative, not infinite, and a number.
fn sane(seconds: f64) -> f64 {
    if seconds > 0.0 {
        seconds.min(f64::MAX)
    } else {
        0.0
    }
}
