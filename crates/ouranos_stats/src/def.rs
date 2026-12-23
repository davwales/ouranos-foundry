use core::fmt;
use std::collections::BTreeMap;
use std::error::Error;

use crate::StatId;

/// Where a stat starts, and the limits of its final value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct StatDef {
    /// The base of everyone who has none of their own.
    pub base: f32,
    /// The least the final value can be. `None` is no limit.
    pub min: Option<f32>,
    /// The most the final value can be. `None` is no limit.
    pub max: Option<f32>,
}

impl StatDef {
    /// A stat that starts here and has no limits.
    #[must_use]
    pub fn new(base: f32) -> Self {
        Self {
            base,
            ..Self::default()
        }
    }

    /// Never lets the final value fall below this.
    #[must_use]
    pub fn min(mut self, least: f32) -> Self {
        self.min = Some(least);
        self
    }

    /// Never lets the final value rise above this.
    #[must_use]
    pub fn max(mut self, most: f32) -> Self {
        self.max = Some(most);
        self
    }

    fn check(&self) -> Result<(), BadStat> {
        let numbers = [Some(self.base), self.min, self.max];
        if let Some(bad) = numbers.into_iter().flatten().find(|n| !n.is_finite()) {
            return Err(BadStat::NotFinite(bad));
        }
        match (self.min, self.max) {
            (Some(min), Some(max)) if min > max => Err(BadStat::MinAboveMax { min, max }),
            _ => Ok(()),
        }
    }

    /// Always gives a finite number, whatever it is given.
    pub(crate) fn limit(&self, value: f32) -> f32 {
        value
            .max(self.min.unwrap_or(f32::MIN))
            .min(self.max.unwrap_or(f32::MAX))
    }
}

/// Every stat in the game, by id. One that is missing starts at 0 and has no limits.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "BTreeMap<K, StatDef>",
        bound(deserialize = "K: StatId + serde::Deserialize<'de>")
    )
)]
pub struct StatDefs<K: StatId> {
    defs: BTreeMap<K, StatDef>,
}

impl<K: StatId> StatDefs<K> {
    /// Checks and collects the definitions.
    ///
    /// # Errors
    ///
    /// When an id comes twice, a number isn't finite, or a `min` is above its `max`.
    pub fn new(defs: impl IntoIterator<Item = (K, StatDef)>) -> Result<Self, StatDefsError<K>> {
        let mut checked = BTreeMap::new();
        for (id, def) in defs {
            let problem = def.check().err();
            let twice = checked.insert(id.clone(), def).is_some();
            if let Some(problem) = problem.or(twice.then_some(BadStat::Twice)) {
                return Err(StatDefsError { id, problem });
            }
        }

        Ok(Self { defs: checked })
    }

    /// The definition of one stat.
    #[must_use]
    pub fn get(&self, stat: &K) -> Option<&StatDef> {
        self.defs.get(stat)
    }

    /// Every stat, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &StatDef)> {
        self.defs.iter()
    }
}

impl<K: StatId> TryFrom<BTreeMap<K, StatDef>> for StatDefs<K> {
    type Error = StatDefsError<K>;

    fn try_from(defs: BTreeMap<K, StatDef>) -> Result<Self, Self::Error> {
        Self::new(defs)
    }
}

/// Which stat has a definition that makes no sense, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct StatDefsError<K> {
    /// The stat.
    pub id: K,
    /// What is wrong with it.
    pub problem: BadStat,
}

/// What can be wrong with the definition of a stat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadStat {
    /// Its base or one of its limits is infinite or not a number.
    NotFinite(f32),
    /// No value fits between its limits.
    MinAboveMax {
        /// The least it can be.
        min: f32,
        /// The most it can be.
        max: f32,
    },
    /// There are two stats with this id.
    Twice,
}

impl<K: fmt::Debug> fmt::Display for StatDefsError<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stat {:?} ", self.id)?;
        match self.problem {
            BadStat::NotFinite(number) => write!(f, "can't have {number} as its base or limit"),
            BadStat::MinAboveMax { min, max } => {
                write!(f, "can't be at least {min} and at most {max}")
            }
            BadStat::Twice => write!(f, "is defined twice"),
        }
    }
}

impl<K: fmt::Debug> Error for StatDefsError<K> {}
