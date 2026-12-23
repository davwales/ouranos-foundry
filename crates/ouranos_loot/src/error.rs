use core::fmt;
use core::ops::RangeInclusive;
use std::error::Error;

/// Why a table can't be built. An `entry` is its position in the table, counted from 0.
#[derive(Clone, Debug, PartialEq)]
pub enum LootTableError {
    /// It has no entries at all.
    NoEntries,
    /// Every weight or chance is 0.
    AllZero,
    /// It never makes a pick: the range is empty, or only 0.
    Rolls(RangeInclusive<u32>),
    /// A weight is negative, infinite or not a number.
    Weight {
        /// Which entry.
        entry: usize,
        /// Its weight.
        weight: f32,
    },
    /// A chance is not from 0 to 1.
    Chance {
        /// Which entry.
        entry: usize,
        /// Its chance.
        chance: f32,
    },
    /// It never drops any of an item: the range is empty, or only 0.
    Quantity {
        /// Which entry.
        entry: usize,
        /// Its quantity.
        quantity: RangeInclusive<u32>,
    },
}

impl fmt::Display for LootTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a loot table ")?;
        match self {
            Self::NoEntries => write!(f, "needs an entry"),
            Self::AllZero => write!(f, "needs an entry with a weight or chance above 0"),
            Self::Rolls(rolls) => write!(f, "can't roll {rolls:?} times"),
            Self::Weight { entry, weight } => {
                write!(f, "can't have a weight of {weight} (entry {entry})")
            }
            Self::Chance { entry, chance } => {
                write!(f, "can't have a chance of {chance} (entry {entry})")
            }
            Self::Quantity { entry, quantity } => {
                write!(f, "can't drop {quantity:?} of an item (entry {entry})")
            }
        }
    }
}

impl Error for LootTableError {}
