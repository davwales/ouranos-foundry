use core::{fmt, iter};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use crate::{ReputationId, ReputationTier};

/// The rules of one scope.
#[derive(Clone, Debug, PartialEq)]
pub struct ScopeDef<K> {
    /// The scope it belongs to. `None` belongs to nothing.
    pub parent: Option<K>,
    /// How much passes between it and its parent, in both directions: from 0, nothing, to 1, all.
    pub factor: f32,
    /// Its standing before anything has happened.
    pub base: f32,
}

impl<K> ScopeDef<K> {
    /// A scope that belongs to nothing.
    #[must_use]
    pub fn top() -> Self {
        Self {
            parent: None,
            factor: 0.5,
            base: 0.0,
        }
    }

    /// A scope that belongs to another. Half of everything passes between them.
    #[must_use]
    pub fn under(parent: K) -> Self {
        Self {
            parent: Some(parent),
            ..Self::top()
        }
    }

    /// Changes how much passes between it and its parent, from 0 to 1.
    #[must_use]
    pub fn factor(mut self, factor: f32) -> Self {
        self.factor = factor;
        self
    }

    /// Makes it start out with this standing. What belongs to it shares in that.
    #[must_use]
    pub fn base(mut self, standing: f32) -> Self {
        self.base = standing;
        self
    }

    fn check(&self) -> Result<(), BadScope<K>> {
        if !(0.0..=1.0).contains(&self.factor) {
            return Err(BadScope::Factor(self.factor));
        }
        if !self.base.is_finite() {
            return Err(BadScope::Base(self.base));
        }
        Ok(())
    }
}

/// The rules of every scope in the game, by id, and the tiers they share.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct ReputationDefs<K: ReputationId, T: ReputationTier = ()> {
    scopes: BTreeMap<K, ScopeDef<K>>,
    children: BTreeMap<K, BTreeSet<K>>,
    /// It has no lowest standing, because it covers everything below the others too.
    lowest_tier: T,
    /// The others, from the lowest up, with the standing each starts at.
    tiers: Vec<(T, f32)>,
}

impl<K: ReputationId> ReputationDefs<K> {
    /// Checks and collects the rules, in any order. The scopes have no tiers yet.
    ///
    /// # Errors
    ///
    /// When an id comes twice, a parent is unknown or belongs to its own child, or a factor or
    /// base makes no sense.
    pub fn new(
        scopes: impl IntoIterator<Item = (K, ScopeDef<K>)>,
    ) -> Result<Self, ReputationDefsError<K>> {
        let mut defs = Self {
            scopes: BTreeMap::new(),
            children: BTreeMap::new(),
            lowest_tier: (),
            tiers: Vec::new(),
        };
        for (id, def) in scopes {
            defs.insert(id, def)?;
        }

        let wrong = defs.iter().find_map(|(id, def)| {
            let parent = def.parent.as_ref()?;
            let mut above = defs.above(id).take(defs.scopes.len());
            let problem = if defs.get(parent).is_none() {
                BadScope::UnknownParent(parent.clone())
            } else if above.any(|(scope, _)| scope == id) {
                BadScope::Loop
            } else {
                return None;
            };
            let id = id.clone();
            Some(ReputationDefsError { id, problem })
        });
        wrong.map_or(Ok(defs), Err)
    }

    /// Names ranges of standing: each tier with the lowest standing that is in it. The first one
    /// also covers everything below.
    ///
    /// # Errors
    ///
    /// When there are none, or when the tiers and their standings don't rise together. If they
    /// didn't, `tier >= Tier::Friendly` would not mean what it says.
    pub fn with_tiers<T: ReputationTier>(
        self,
        tiers: impl IntoIterator<Item = (T, f32)>,
    ) -> Result<ReputationDefs<K, T>, TiersError<T>> {
        let mut tiers: Vec<_> = tiers.into_iter().collect();
        tiers.sort_by_key(|(tier, _)| *tier);
        for ((below, low), (tier, high)) in tiers.iter().zip(tiers.iter().skip(1)) {
            if !(below < tier && low < high) {
                return Err(TiersError::NotAbove {
                    tier: *tier,
                    below: *below,
                });
            }
        }

        let mut tiers = tiers.into_iter();
        let (lowest_tier, _) = tiers.next().ok_or(TiersError::Empty)?;
        Ok(ReputationDefs {
            scopes: self.scopes,
            children: self.children,
            lowest_tier,
            tiers: tiers.collect(),
        })
    }
}

impl<K: ReputationId, T: ReputationTier> ReputationDefs<K, T> {
    /// Adds a scope while the game runs, such as a generated town. Its parent has to be there
    /// already. What has been done to that parent counts for it at once.
    ///
    /// # Errors
    ///
    /// For the same reasons as [`new`](ReputationDefs::new). Then nothing is added.
    pub fn add(&mut self, id: K, def: ScopeDef<K>) -> Result<(), ReputationDefsError<K>> {
        if let Some(parent) = &def.parent
            && self.get(parent).is_none()
        {
            let problem = BadScope::UnknownParent(parent.clone());
            return Err(ReputationDefsError { id, problem });
        }
        self.insert(id, def)
    }

    /// The rules of one scope.
    #[must_use]
    pub fn get(&self, id: &K) -> Option<&ScopeDef<K>> {
        self.scopes.get(id)
    }

    /// Every scope, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &ScopeDef<K>)> {
        self.scopes.iter()
    }

    pub(crate) fn tier_at(&self, standing: f32) -> T {
        self.tiers
            .iter()
            .rfind(|(_, lowest)| standing >= *lowest)
            .map_or(self.lowest_tier, |(tier, _)| *tier)
    }

    /// The parents of a scope, from near to far, and how much passes between it and each.
    pub(crate) fn above<'a>(&'a self, id: &K) -> impl Iterator<Item = (&'a K, f64)> {
        let mut share = 1.0;
        let mut below = self.get(id);
        iter::from_fn(move || {
            let def = below?;
            let parent = def.parent.as_ref()?;
            share *= f64::from(def.factor);
            below = self.get(parent);
            Some((parent, share))
        })
    }

    /// Everything that belongs to a scope, each before its own children, and how much passes
    /// between it and each.
    pub(crate) fn below<'a>(&'a self, id: &K) -> impl Iterator<Item = (&'a K, f64)> {
        let children = move |id: &K, share: f64| {
            // Backwards, because the last one is taken first.
            let children = self.children.get(id).into_iter().flatten().rev();
            children.filter_map(move |child| {
                let factor = f64::from(self.get(child)?.factor);
                Some((child, share * factor))
            })
        };
        let mut next: Vec<_> = children(id, 1.0).collect();
        iter::from_fn(move || {
            let (id, share) = next.pop()?;
            next.extend(children(id, share));
            Some((id, share))
        })
    }

    fn insert(&mut self, id: K, def: ScopeDef<K>) -> Result<(), ReputationDefsError<K>> {
        let problem = def.check().err();
        let twice = self.get(&id).is_some();
        if let Some(problem) = problem.or(twice.then_some(BadScope::Twice)) {
            return Err(ReputationDefsError { id, problem });
        }
        if let Some(parent) = &def.parent {
            let children = self.children.entry(parent.clone()).or_default();
            children.insert(id.clone());
        }
        self.scopes.insert(id, def);
        Ok(())
    }
}

/// Which scope has rules that make no sense, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct ReputationDefsError<K> {
    /// The scope.
    pub id: K,
    /// What is wrong with it.
    pub problem: BadScope<K>,
}

/// What can be wrong with the rules of a scope.
#[derive(Clone, Debug, PartialEq)]
pub enum BadScope<K> {
    /// It belongs to this scope, which has no rules.
    UnknownParent(K),
    /// It belongs to itself, by way of its parents.
    Loop,
    /// Its factor is not from 0 to 1.
    Factor(f32),
    /// Its base is not a finite number.
    Base(f32),
    /// There are two scopes with this id.
    Twice,
}

impl<K: fmt::Debug> fmt::Display for ReputationDefsError<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "scope {:?} ", self.id)?;
        match &self.problem {
            BadScope::UnknownParent(parent) => {
                write!(f, "belongs to {parent:?}, which is not defined")
            }
            BadScope::Loop => write!(f, "belongs to itself, by way of its parents"),
            BadScope::Factor(factor) => write!(f, "can't have a factor of {factor}: it is 0 to 1"),
            BadScope::Base(base) => write!(f, "can't have a base of {base}"),
            BadScope::Twice => write!(f, "is defined twice"),
        }
    }
}

impl<K: fmt::Debug> Error for ReputationDefsError<K> {}

/// What can be wrong with a list of tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiersError<T> {
    /// There are none. A game without tiers leaves out `with_tiers`.
    Empty,
    /// One doesn't start above the one that comes before it in the enum.
    NotAbove {
        /// The tier that starts too low, or comes twice.
        tier: T,
        /// The one it has to start above.
        below: T,
    },
}

impl<T: fmt::Debug> fmt::Display for TiersError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "there are no tiers"),
            Self::NotAbove { tier, below } => {
                write!(
                    f,
                    "tier {tier:?} has to start at a higher standing than {below:?}"
                )
            }
        }
    }
}

impl<T: fmt::Debug> Error for TiersError<T> {}
