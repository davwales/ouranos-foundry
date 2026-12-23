use core::ops::{Add, Mul};
use std::collections::{BTreeMap, BTreeSet};

use crate::{Change, Modifier, StatDefs, StatId, StatSource};

/// The stats of one character: the bases it has of its own, and the modifiers it was given.
///
/// Final values are worked out when they are read, so none can be out of date.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        // As a map, JSON would refuse an id like `Resist(Fire)`.
        into = "Vec<(K, f32)>",
        from = "Vec<(K, f32)>",
        bound(
            serialize = "K: StatId + serde::Serialize, S: StatSource",
            deserialize = "K: StatId + serde::Deserialize<'de>, S: StatSource"
        )
    )
)]
pub struct Stats<K: StatId, S: StatSource> {
    bases: BTreeMap<K, f32>,
    modifiers: Vec<(S, Modifier<K>)>,
}

/// The final value of a stat moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatReport<K> {
    /// The stat.
    pub id: K,
    /// Its final value before the change.
    pub before: f32,
    /// Its final value now.
    pub after: f32,
}

// Derived, this would ask for a default id and a default source.
impl<K: StatId, S: StatSource> Default for Stats<K, S> {
    fn default() -> Self {
        Self {
            bases: BTreeMap::new(),
            modifiers: Vec::new(),
        }
    }
}

impl<K: StatId, S: StatSource> Stats<K, S> {
    /// Stats with some bases of their own. The others start where their definition says.
    #[must_use]
    pub fn new(bases: impl IntoIterator<Item = (K, f32)>) -> Self {
        let mut stats = Self::default();
        for (stat, base) in bases {
            stats.set_base(stat, base);
        }
        stats
    }

    /// The final value: `(base + adds) × (1 + percents) × factors`, or the override that wins,
    /// within the limits of the stat. Always a finite number.
    #[must_use]
    pub fn value(&self, defs: &StatDefs<K>, stat: &K) -> f32 {
        let (mut adds, mut percents, mut factors) = (Vec::new(), Vec::new(), Vec::new());
        let mut winner = None;
        for (_, change) in self.modifiers(stat) {
            match change {
                Change::Add(amount) => adds.push(amount),
                Change::Percent(part) => percents.push(part),
                Change::Multiply(factor) => factors.push(factor),
                Change::Override { value, priority } => {
                    if winner.is_none_or(|(highest, _)| priority >= highest) {
                        winner = Some((priority, value));
                    }
                }
            }
        }

        let value = match winner {
            Some((_, value)) => value,
            None => {
                combine(self.base(defs, stat), adds, f32::add)
                    * combine(1.0, percents, f32::add)
                    * combine(1.0, factors, f32::mul)
            }
        };
        defs.get(stat).copied().unwrap_or_default().limit(value)
    }

    /// The value before modifiers and limits.
    #[must_use]
    pub fn base(&self, defs: &StatDefs<K>, stat: &K) -> f32 {
        let own = self.bases.get(stat).copied();
        own.or_else(|| defs.get(stat).map(|def| def.base))
            .unwrap_or_default()
    }

    /// The modifiers of one stat and who gives them, in the order they were given.
    pub fn modifiers(&self, stat: &K) -> impl Iterator<Item = (&S, Change)> {
        self.modifiers
            .iter()
            .filter(move |(_, modifier)| modifier.stat == *stat)
            .map(|(source, modifier)| (source, modifier.change))
    }

    /// Gives a stat a base of its own, as a level-up does. One that isn't finite is ignored.
    pub fn set_base(&mut self, stat: K, base: f32) {
        if base.is_finite() {
            self.bases.insert(stat, base);
        }
    }

    /// Makes these the modifiers this source gives, in place of any it gave before. The same ones
    /// again change nothing. One whose number isn't finite is left out.
    pub fn set_modifiers(&mut self, source: S, modifiers: impl IntoIterator<Item = Modifier<K>>) {
        let finite = modifiers.into_iter().filter(Modifier::is_finite);
        let new: Vec<_> = finite.map(|modifier| (source.clone(), modifier)).collect();
        let old = self.modifiers.iter().filter(|(giver, _)| *giver == source);
        if !old.eq(&new) {
            self.remove_modifiers(&source);
            self.modifiers.extend(new);
        }
    }

    /// Takes away everything this source gives.
    pub fn remove_modifiers(&mut self, source: &S) {
        self.modifiers.retain(|(giver, _)| giver != source);
    }

    /// Makes any number of changes, and reports each stat whose final value moved, once, in the
    /// order of their ids. What happens in between doesn't count.
    #[must_use]
    pub fn change(
        &mut self,
        defs: &StatDefs<K>,
        change: impl FnOnce(&mut Self),
    ) -> Vec<StatReport<K>> {
        let before = self.clone();
        change(self);
        self.moved_since(&before, defs)
    }

    pub(crate) fn moved_since(&self, before: &Self, defs: &StatDefs<K>) -> Vec<StatReport<K>> {
        let touched: BTreeSet<&K> = before.touched().chain(self.touched()).collect();
        touched
            .into_iter()
            .map(|stat| StatReport {
                id: stat.clone(),
                before: before.value(defs, stat),
                after: self.value(defs, stat),
            })
            .filter(|report| report.before != report.after)
            .collect()
    }

    /// Every stat that may be worth something else than its definition says.
    fn touched(&self) -> impl Iterator<Item = &K> {
        let modified = self.modifiers.iter().map(|(_, modifier)| &modifier.stat);
        self.bases.keys().chain(modified)
    }
}

impl<K: StatId, S: StatSource> From<Vec<(K, f32)>> for Stats<K, S> {
    fn from(bases: Vec<(K, f32)>) -> Self {
        Self::new(bases)
    }
}

impl<K: StatId, S: StatSource> From<Stats<K, S>> for Vec<(K, f32)> {
    fn from(stats: Stats<K, S>) -> Self {
        stats.bases.into_iter().collect()
    }
}

/// Goes from the largest number to the smallest. In the order they were given, the same modifiers
/// could differ in the last digit, and a swap of two equal items would be reported.
fn combine(start: f32, mut numbers: Vec<f32>, with: fn(f32, f32) -> f32) -> f32 {
    numbers.sort_by(|a, b| b.total_cmp(a));
    numbers.into_iter().fold(start, with)
}
