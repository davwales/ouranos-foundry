use core::fmt;
use std::collections::BTreeMap;
use std::error::Error;

use crate::EffectId;

/// The rules of one effect.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct EffectDef {
    /// How long it stays.
    pub lasts: Lasts,
    /// The time between two ticks. `None` never ticks.
    pub tick_every: Option<f64>,
    /// What applying it does while it is active.
    pub stacking: Stacking,
    /// The most stacks it can have. `None` is no limit.
    pub max_stacks: Option<u32>,
}

impl EffectDef {
    /// An effect that wears off after this long.
    #[must_use]
    pub fn timed(seconds: f64) -> Self {
        Self {
            lasts: Lasts::For(seconds),
            ..Self::default()
        }
    }

    /// An effect that stays until it is removed.
    #[must_use]
    pub fn lasting() -> Self {
        Self::default()
    }

    /// Makes it tick, first after this long and then every time it passes again.
    #[must_use]
    pub fn tick_every(mut self, seconds: f64) -> Self {
        self.tick_every = Some(seconds);
        self
    }

    /// Chooses what applying it does while it is active.
    #[must_use]
    pub fn stacking(mut self, stacking: Stacking) -> Self {
        self.stacking = stacking;
        self
    }

    /// Limits how many stacks it can have.
    #[must_use]
    pub fn max_stacks(mut self, most: u32) -> Self {
        self.max_stacks = Some(most);
        self
    }

    fn check(&self) -> Result<(), BadEffect> {
        let is_time = |seconds: f64| seconds > 0.0 && seconds.is_finite();
        match (self.lasts, self.tick_every, self.max_stacks) {
            (Lasts::For(seconds), _, _) if !is_time(seconds) => Err(BadEffect::Duration(seconds)),
            (_, Some(seconds), _) if !is_time(seconds) => Err(BadEffect::TickEvery(seconds)),
            (_, _, Some(0)) => Err(BadEffect::NoStacks),
            _ => Ok(()),
        }
    }
}

/// How long an effect stays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Lasts {
    /// Until something removes it.
    #[default]
    UntilRemoved,
    /// For this many seconds, or turns, or whatever `advance` counts.
    For(f64),
}

/// What applying an effect does while the same one is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Stacking {
    /// Starts its time again.
    #[default]
    Restart,
    /// Adds a stack, up to the limit, and starts its time again.
    AddStack,
    /// Adds its time to what is left.
    AddTime,
    /// Nothing.
    Ignore,
}

/// The rules of every effect in the game, by id.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "BTreeMap<K, EffectDef>",
        bound(deserialize = "K: EffectId + serde::Deserialize<'de>")
    )
)]
pub struct EffectDefs<K: EffectId> {
    defs: BTreeMap<K, EffectDef>,
}

impl<K: EffectId> EffectDefs<K> {
    /// Checks and collects the rules.
    ///
    /// # Errors
    ///
    /// When an id comes twice, or a duration, tick time or stack limit makes no sense.
    pub fn new(defs: impl IntoIterator<Item = (K, EffectDef)>) -> Result<Self, EffectDefsError<K>> {
        let mut checked = BTreeMap::new();
        for (id, def) in defs {
            let problem = def.check().err();
            let twice = checked.insert(id.clone(), def).is_some();
            if let Some(problem) = problem.or(twice.then_some(BadEffect::Twice)) {
                return Err(EffectDefsError { id, problem });
            }
        }

        Ok(Self { defs: checked })
    }

    /// The rules of one effect.
    #[must_use]
    pub fn get(&self, id: &K) -> Option<&EffectDef> {
        self.defs.get(id)
    }

    /// Every effect, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &EffectDef)> {
        self.defs.iter()
    }
}

impl<K: EffectId> TryFrom<BTreeMap<K, EffectDef>> for EffectDefs<K> {
    type Error = EffectDefsError<K>;

    fn try_from(defs: BTreeMap<K, EffectDef>) -> Result<Self, Self::Error> {
        Self::new(defs)
    }
}

/// Which effect has rules that make no sense, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectDefsError<K> {
    /// The effect.
    pub id: K,
    /// What is wrong with it.
    pub problem: BadEffect,
}

/// What can be wrong with the rules of an effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadEffect {
    /// It doesn't last a positive, finite time.
    Duration(f64),
    /// It doesn't tick every positive, finite time.
    TickEvery(f64),
    /// It can't have even one stack.
    NoStacks,
    /// There are two effects with this id.
    Twice,
}

impl<K: fmt::Debug> fmt::Display for EffectDefsError<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "effect {:?} ", self.id)?;
        match self.problem {
            BadEffect::Duration(seconds) => write!(f, "can't last {seconds} seconds"),
            BadEffect::TickEvery(seconds) => write!(f, "can't tick every {seconds} seconds"),
            BadEffect::NoStacks => write!(f, "can't have a limit of 0 stacks"),
            BadEffect::Twice => write!(f, "is defined twice"),
        }
    }
}

impl<K: fmt::Debug> Error for EffectDefsError<K> {}
