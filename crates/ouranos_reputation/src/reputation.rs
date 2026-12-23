use std::collections::BTreeMap;

use crate::{ReputationDefs, ReputationId, ReputationTier};

/// What one character has done to its standing with every scope: the changes made to each, and the
/// pins. The standings themselves follow from the [`ReputationDefs`].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        // As a map, JSON would refuse an id like `Town(7)`.
        into = "Vec<(K, Record)>",
        from = "Vec<(K, Record)>",
        bound(
            serialize = "K: ReputationId + serde::Serialize",
            deserialize = "K: ReputationId + serde::Deserialize<'de>"
        )
    )
)]
pub struct Reputation<K: ReputationId> {
    records: BTreeMap<K, Record>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
struct Record {
    /// Everything done to this scope itself, added up.
    change: f32,
    pin: Option<f32>,
}

/// One scope whose standing moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReputationReport<K, T = ()> {
    /// The scope.
    pub id: K,
    /// The standing it had.
    pub before: f32,
    /// The standing it has now.
    pub after: f32,
    /// The tier it was in.
    pub tier_before: T,
    /// The tier it is in now, often the same.
    pub tier_after: T,
}

// Derived, this would ask for a default id.
impl<K: ReputationId> Default for Reputation<K> {
    fn default() -> Self {
        Self {
            records: BTreeMap::new(),
        }
    }
}

impl<K: ReputationId> Reputation<K> {
    /// The standing with a scope: where it is pinned, or else its own and its share of the rest of
    /// its line. 0 if `defs` doesn't have it.
    #[must_use]
    pub fn standing<T: ReputationTier>(&self, defs: &ReputationDefs<K, T>, id: &K) -> f32 {
        let Some(def) = defs.get(id) else {
            return 0.0;
        };
        if let Some(pin) = self.pinned(id) {
            return pin;
        }

        // In f64, so that no sum of f32 overflows and the order of adding doesn't show.
        let base = |id| defs.get(id).map_or(0.0, |def| f64::from(def.base));
        let from_above = defs
            .above(id)
            .map(|(parent, share)| share * (base(parent) + self.change_of(parent)));
        let from_below = defs
            .below(id)
            .map(|(child, share)| share * self.change_of(child));
        let own = f64::from(def.base) + self.change_of(id);
        limit(own + from_above.sum::<f64>() + from_below.sum::<f64>())
    }

    /// The tier that the standing with a scope falls in.
    #[must_use]
    pub fn tier<T: ReputationTier>(&self, defs: &ReputationDefs<K, T>, id: &K) -> T {
        defs.tier_at(self.standing(defs, id))
    }

    /// Where the standing with a scope is pinned, if it is.
    #[must_use]
    pub fn pinned(&self, id: &K) -> Option<f32> {
        self.records.get(id)?.pin
    }

    /// Raises the standing with a scope, or lowers it with a negative amount. The rest of its line
    /// shares in it. Tells which standings moved: the scope's own, its parents' from near to far,
    /// and then those of everything below it, each before its own children.
    ///
    /// Does nothing if `defs` doesn't have the scope, or the amount is not a finite number.
    #[must_use]
    pub fn change<T: ReputationTier>(
        &mut self,
        defs: &ReputationDefs<K, T>,
        id: K,
        amount: f32,
    ) -> Vec<ReputationReport<K, T>> {
        if defs.get(&id).is_none() || !amount.is_finite() || amount == 0.0 {
            return Vec::new();
        }

        let above = defs.above(&id).map(|(parent, _)| parent);
        let below = defs.below(&id).map(|(child, _)| child);
        let line: Vec<_> = core::iter::once(&id)
            .chain(above)
            .chain(below)
            .map(|scope| (scope, self.standing(defs, scope)))
            .collect();

        let record = self.records.entry(id.clone()).or_default();
        record.change = limit(f64::from(record.change) + f64::from(amount));
        line.into_iter()
            .filter_map(|(scope, before)| self.report(defs, scope, before))
            .collect()
    }

    /// Fixes the standing with a scope, whatever happens on its line. Changes are still recorded,
    /// and what belongs to the scope shares in those and not in the pin. `None` if its standing
    /// was the same already, `defs` doesn't have it, or the standing is not a finite number.
    #[must_use]
    pub fn pin<T: ReputationTier>(
        &mut self,
        defs: &ReputationDefs<K, T>,
        id: K,
        standing: f32,
    ) -> Option<ReputationReport<K, T>> {
        if defs.get(&id).is_none() || !standing.is_finite() {
            return None;
        }
        let before = self.standing(defs, &id);
        self.records.entry(id.clone()).or_default().pin = Some(standing);
        self.report(defs, &id, before)
    }

    /// Lets go of a pinned scope. Its standing is then what it would have been without the pin.
    /// `None` if that is the same, or it wasn't pinned.
    #[must_use]
    pub fn unpin<T: ReputationTier>(
        &mut self,
        defs: &ReputationDefs<K, T>,
        id: &K,
    ) -> Option<ReputationReport<K, T>> {
        let before = self.standing(defs, id);
        self.records.get_mut(id)?.pin = None;
        self.report(defs, id, before)
    }

    fn change_of(&self, id: &K) -> f64 {
        self.records
            .get(id)
            .map_or(0.0, |record| f64::from(record.change))
    }

    fn report<T: ReputationTier>(
        &self,
        defs: &ReputationDefs<K, T>,
        id: &K,
        before: f32,
    ) -> Option<ReputationReport<K, T>> {
        let after = self.standing(defs, id);
        (after != before).then(|| ReputationReport {
            id: id.clone(),
            before,
            after,
            tier_before: defs.tier_at(before),
            tier_after: defs.tier_at(after),
        })
    }
}

impl<K: ReputationId> From<Vec<(K, Record)>> for Reputation<K> {
    fn from(records: Vec<(K, Record)>) -> Self {
        Self {
            records: records.into_iter().collect(),
        }
    }
}

impl<K: ReputationId> From<Reputation<K>> for Vec<(K, Record)> {
    fn from(reputation: Reputation<K>) -> Self {
        reputation.records.into_iter().collect()
    }
}

/// The nearest f32 that is still a number to count with.
fn limit(value: f64) -> f32 {
    value.clamp(f32::MIN.into(), f32::MAX.into()) as f32
}
