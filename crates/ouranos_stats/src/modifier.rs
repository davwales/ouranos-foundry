/// A change to one stat. Plain data, for the definition of an item, an effect or a talent.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Modifier<K> {
    /// The stat it changes.
    pub stat: K,
    /// What it does to it.
    pub change: Change,
}

/// What a modifier does to its stat. The order they were given in makes no difference, except
/// between two overrides of the same priority.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Change {
    /// Adds to the base.
    Add(f32),
    /// Adds this part of the base and everything added to it: 0.2 is +20%. Two of them add up, so
    /// +20% and +30% make +50%.
    Percent(f32),
    /// Multiplies the result: 1.5 is half as much again. Two of them multiply each other.
    Multiply(f32),
    /// Replaces the result, whatever the other modifiers say.
    Override {
        /// What the stat becomes, within its limits.
        value: f32,
        /// The highest wins. Between equals, the latest.
        #[cfg_attr(feature = "serde", serde(default))]
        priority: i32,
    },
}

impl<K> Modifier<K> {
    /// Adds to the base of a stat.
    #[must_use]
    pub fn add(stat: K, amount: f32) -> Self {
        let change = Change::Add(amount);
        Self { stat, change }
    }

    /// Raises a stat by a part of itself: 0.2 is +20%.
    #[must_use]
    pub fn percent(stat: K, part: f32) -> Self {
        let change = Change::Percent(part);
        Self { stat, change }
    }

    /// Multiplies a stat: 1.5 is half as much again.
    #[must_use]
    pub fn multiply(stat: K, factor: f32) -> Self {
        let change = Change::Multiply(factor);
        Self { stat, change }
    }

    /// Replaces the value of a stat, unless an override of a higher priority does.
    #[must_use]
    pub fn override_to(stat: K, value: f32, priority: i32) -> Self {
        let change = Change::Override { value, priority };
        Self { stat, change }
    }

    pub(crate) fn is_finite(&self) -> bool {
        let (Change::Add(number)
        | Change::Percent(number)
        | Change::Multiply(number)
        | Change::Override { value: number, .. }) = self.change;
        number.is_finite()
    }
}
