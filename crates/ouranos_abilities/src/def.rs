use core::fmt;
use std::collections::BTreeMap;
use std::error::Error;

use crate::AbilityId;
use crate::cooldown::is_time;

/// The rules of one ability.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct AbilityDef {
    /// How long one charge takes to come back. With 0 it is always ready.
    pub cooldown: f64,
    /// How many times it can be used before it has to wait.
    pub charges: u32,
    /// What it costs, or costs per second if its hold is [`HoldCost::Drained`]. What it is paid
    /// with is up to the game.
    pub cost: f32,
    /// How it is held. `None` is used at once.
    pub hold: Option<HoldDef>,
}

impl Default for AbilityDef {
    fn default() -> Self {
        Self {
            cooldown: 0.0,
            charges: 1,
            cost: 0.0,
            hold: None,
        }
    }
}

impl AbilityDef {
    /// An ability that is free, always ready and used at once. The other methods add to it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes it wait this long after it is used.
    #[must_use]
    pub fn cooldown(mut self, seconds: f64) -> Self {
        self.cooldown = seconds;
        self
    }

    /// Stores this many uses, which come back one at a time. No use without a cooldown.
    #[must_use]
    pub fn charges(mut self, most: u32) -> Self {
        self.charges = most;
        self
    }

    /// Makes it cost something.
    #[must_use]
    pub fn cost(mut self, cost: f32) -> Self {
        self.cost = cost;
        self
    }

    /// Makes it one that is held, and used when it is let go.
    #[must_use]
    pub fn hold(mut self, hold: HoldDef) -> Self {
        self.hold = Some(hold);
        self
    }

    fn check(&self) -> Result<(), BadAbility> {
        let is_amount = |amount: f64| amount >= 0.0 && amount.is_finite();
        if !is_amount(self.cooldown) {
            return Err(BadAbility::Cooldown(self.cooldown));
        }
        if self.charges == 0 {
            return Err(BadAbility::NoCharges);
        }
        if !is_amount(self.cost.into()) {
            return Err(BadAbility::Cost(self.cost));
        }
        match self.hold {
            Some(HoldDef {
                shortest, longest, ..
            }) if !is_amount(shortest)
                || longest.is_some_and(|longest| !is_time(longest) || longest < shortest) =>
            {
                Err(BadAbility::Hold { shortest, longest })
            }
            _ => Ok(()),
        }
    }
}

/// How an ability is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct HoldDef {
    /// Let go before this, it is cancelled.
    pub shortest: f64,
    /// When it is at full power. It can be held on after that. `None` is at full power from the
    /// start.
    pub longest: Option<f64>,
    /// How it is paid for.
    pub pays: HoldCost,
}

impl HoldDef {
    /// A hold whose power grows from 0 to 1 over this time: a drawn bow, a charged jump.
    #[must_use]
    pub fn up_to(seconds: f64) -> Self {
        Self {
            longest: Some(seconds),
            ..Self::default()
        }
    }

    /// A hold that is always at full power: a beam, a raised shield.
    #[must_use]
    pub fn endless() -> Self {
        Self::default()
    }

    /// Cancels it when it is let go before this.
    #[must_use]
    pub fn at_least(mut self, seconds: f64) -> Self {
        self.shortest = seconds;
        self
    }

    /// Chooses how it is paid for.
    #[must_use]
    pub fn paid(mut self, pays: HoldCost) -> Self {
        self.pays = pays;
        self
    }
}

/// How a held ability is paid for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HoldCost {
    /// Its cost, when it is let go.
    #[default]
    Fixed,
    /// Its cost times its power, when it is let go.
    Scaled,
    /// Its cost for every second it is held, as it is held. The game collects it with
    /// [`Abilities::pay_holds`](crate::Abilities::pay_holds).
    Drained,
}

/// The rules of every ability in the game, by id.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "BTreeMap<K, AbilityDef>",
        bound(deserialize = "K: AbilityId + serde::Deserialize<'de>")
    )
)]
pub struct AbilityDefs<K: AbilityId> {
    defs: BTreeMap<K, AbilityDef>,
}

impl<K: AbilityId> AbilityDefs<K> {
    /// Checks and collects the rules.
    ///
    /// # Errors
    ///
    /// When an id comes twice, or a time, a cost or the number of charges makes no sense.
    pub fn new(
        defs: impl IntoIterator<Item = (K, AbilityDef)>,
    ) -> Result<Self, AbilityDefsError<K>> {
        let mut checked = BTreeMap::new();
        for (id, def) in defs {
            let problem = def.check().err();
            let twice = checked.insert(id.clone(), def).is_some();
            if let Some(problem) = problem.or(twice.then_some(BadAbility::Twice)) {
                return Err(AbilityDefsError { id, problem });
            }
        }

        Ok(Self { defs: checked })
    }

    /// The rules of one ability.
    #[must_use]
    pub fn get(&self, id: &K) -> Option<&AbilityDef> {
        self.defs.get(id)
    }

    /// Every ability, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &AbilityDef)> {
        self.defs.iter()
    }
}

impl<K: AbilityId> TryFrom<BTreeMap<K, AbilityDef>> for AbilityDefs<K> {
    type Error = AbilityDefsError<K>;

    fn try_from(defs: BTreeMap<K, AbilityDef>) -> Result<Self, Self::Error> {
        Self::new(defs)
    }
}

/// Which ability has rules that make no sense, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct AbilityDefsError<K> {
    /// The ability.
    pub id: K,
    /// What is wrong with it.
    pub problem: BadAbility,
}

/// What can be wrong with the rules of an ability.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadAbility {
    /// Its cooldown is negative or not finite.
    Cooldown(f64),
    /// It can't be used even once.
    NoCharges,
    /// Its cost is negative or not finite.
    Cost(f32),
    /// Its hold ends before it may be let go, or one of the two is not a time.
    Hold {
        /// Its shortest hold.
        shortest: f64,
        /// Its longest hold.
        longest: Option<f64>,
    },
    /// There are two abilities with this id.
    Twice,
}

impl<K: fmt::Debug> fmt::Display for AbilityDefsError<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ability {:?} ", self.id)?;
        match self.problem {
            BadAbility::Cooldown(seconds) => {
                write!(f, "can't have a cooldown of {seconds} seconds")
            }
            BadAbility::NoCharges => write!(f, "can't have 0 charges"),
            BadAbility::Cost(cost) => write!(f, "can't cost {cost}"),
            BadAbility::Hold {
                shortest,
                longest: Some(longest),
            } => write!(f, "can't be held for {shortest} to {longest} seconds"),
            BadAbility::Hold { shortest, .. } => {
                write!(f, "can't be held for at least {shortest} seconds")
            }
            BadAbility::Twice => write!(f, "is defined twice"),
        }
    }
}

impl<K: fmt::Debug> Error for AbilityDefsError<K> {}
