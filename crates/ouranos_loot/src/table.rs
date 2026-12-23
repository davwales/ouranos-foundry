use core::ops::RangeInclusive;

use ouranos_rng::{Draw, SeededRng};

use crate::LootTableError;

/// What a roll dropped: an item of the game's own, and how many of it. Never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Loot<T> {
    /// What dropped.
    pub item: T,
    /// How many of it.
    pub quantity: u32,
}

/// What one entry of a table drops.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub enum LootEntry<T> {
    /// Nothing, for a pick that comes up empty.
    Nothing,
    /// One of an item.
    One(T),
    /// A number of an item, every number in the range equally likely. 0 of it is not a drop.
    Many(T, RangeInclusive<u32>),
    /// Whatever a roll of this table drops.
    Table(LootTable<T>),
}

/// What can drop, and how likely. It is checked when it is built, so rolling it can't fail.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "Unchecked<T>"))]
pub struct LootTable<T> {
    rule: Rule,
    entries: Vec<(f32, LootEntry<T>)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Rule {
    Pick {
        rolls: RangeInclusive<u32>,
        repeats: bool,
    },
    Chances,
}

impl<T> LootTable<T> {
    /// Picks one entry per roll, each as likely as its share of all the weights.
    ///
    /// # Errors
    ///
    /// When the table makes no sense: see [`LootTableError`].
    pub fn pick(
        rolls: RangeInclusive<u32>,
        entries: impl IntoIterator<Item = (f32, LootEntry<T>)>,
    ) -> Result<Self, LootTableError> {
        let repeats = true;
        Self::checked(Rule::Pick { rolls, repeats }, entries)
    }

    /// Like [`pick`](Self::pick), but picks no entry twice in one roll of the table, except
    /// [`LootEntry::Nothing`]. It stops early when there is nothing left to pick.
    ///
    /// # Errors
    ///
    /// When the table makes no sense: see [`LootTableError`].
    pub fn pick_distinct(
        rolls: RangeInclusive<u32>,
        entries: impl IntoIterator<Item = (f32, LootEntry<T>)>,
    ) -> Result<Self, LootTableError> {
        let repeats = false;
        Self::checked(Rule::Pick { rolls, repeats }, entries)
    }

    /// Gives every entry a chance of its own, from 0 for never to 1 for always. One roll can drop
    /// all of them, or none.
    ///
    /// # Errors
    ///
    /// When the table makes no sense: see [`LootTableError`].
    pub fn chances(
        entries: impl IntoIterator<Item = (f32, LootEntry<T>)>,
    ) -> Result<Self, LootTableError> {
        Self::checked(Rule::Chances, entries)
    }

    fn checked(
        rule: Rule,
        entries: impl IntoIterator<Item = (f32, LootEntry<T>)>,
    ) -> Result<Self, LootTableError> {
        let never = |range: &RangeInclusive<u32>| range.is_empty() || *range.end() == 0;
        let entries: Vec<_> = entries.into_iter().collect();

        if let Rule::Pick { rolls, .. } = &rule
            && never(rolls)
        {
            return Err(LootTableError::Rolls(rolls.clone()));
        }
        for (entry, (weight, what)) in entries.iter().enumerate() {
            let weight = *weight;
            match rule {
                Rule::Pick { .. } if !(weight >= 0.0 && weight.is_finite()) => {
                    return Err(LootTableError::Weight { entry, weight });
                }
                Rule::Chances if !(0.0..=1.0).contains(&weight) => {
                    let chance = weight;
                    return Err(LootTableError::Chance { entry, chance });
                }
                _ => {}
            }
            if let LootEntry::Many(_, quantity) = what
                && never(quantity)
            {
                let quantity = quantity.clone();
                return Err(LootTableError::Quantity { entry, quantity });
            }
        }
        if entries.is_empty() {
            return Err(LootTableError::NoEntries);
        }
        if entries.iter().all(|(weight, _)| *weight == 0.0) {
            return Err(LootTableError::AllZero);
        }

        Ok(Self { rule, entries })
    }

    /// Each entry with the weight or chance it has in this roll.
    fn reweighed(&self, reweigh: Reweigh<T>) -> impl Iterator<Item = (f32, &LootEntry<T>)> {
        self.entries.iter().map(move |(weight, entry)| {
            let weight = *weight;
            let always = self.rule == Rule::Chances && weight == 1.0;
            let new = match entry {
                LootEntry::Nothing => weight,
                LootEntry::One(item) | LootEntry::Many(item, _) => reweigh(item, weight),
                LootEntry::Table(table) => match table.likelier(reweigh) {
                    times if always && times > 0.0 => weight,
                    times => (f64::from(weight) * times) as f32,
                },
            };
            let usable = new > 0.0 && new.is_finite();
            (if usable { new } else { 0.0 }, entry)
        })
    }

    /// How many times likelier `reweigh` makes what it leaves in this table. A weight says nothing
    /// outside its table, so the table has to pass it on. A chance needs no such help.
    fn likelier(&self, reweigh: Reweigh<T>) -> f64 {
        let (mut before, mut after) = (0.0, 0.0);
        for ((old, _), (new, _)) in self.entries.iter().zip(self.reweighed(reweigh)) {
            if new > 0.0 {
                before += f64::from(*old);
                after += f64::from(new);
            }
        }

        match self.rule {
            _ if after == 0.0 => 0.0,
            Rule::Pick { .. } if before > 0.0 => after / before,
            _ => 1.0,
        }
    }
}

impl<T: Clone> LootTable<T> {
    /// Rolls the table once. Uses one number of `rng`, whatever drops.
    #[must_use]
    pub fn roll(&self, rng: &mut impl Draw) -> Vec<Loot<T>> {
        self.roll_with(rng, |_, weight| weight)
    }

    /// Rolls with other weights, for this roll only. `reweigh` is given each item with its weight
    /// or chance, in nested tables too, and answers with the one to use. 0 leaves the item out. It
    /// may be asked about an item more than once.
    #[must_use]
    pub fn roll_with(&self, rng: &mut impl Draw, reweigh: impl Fn(&T, f32) -> f32) -> Vec<Loot<T>> {
        let mut drops = Vec::new();
        self.roll_into(SeededRng::new(rng.next_u64(), 0), &reweigh, &mut drops);
        drops
    }

    // Each pick and each chance has a stream of its own, so what one of them drops never shifts the
    // numbers of the next.
    fn roll_into(&self, mut rng: SeededRng, reweigh: Reweigh<T>, drops: &mut Vec<Loot<T>>) {
        match &self.rule {
            Rule::Pick { rolls, repeats } => {
                let mut entries: Vec<_> = self.reweighed(reweigh).collect();
                for _ in 0..count(&mut rng, rolls) {
                    let mut rng = rng.derive();
                    let picked = rng.pick_weighted(entries.iter().map(|(weight, _)| *weight));
                    let Some((weight, entry)) = picked.and_then(|index| entries.get_mut(index))
                    else {
                        break;
                    };
                    entry.roll_into(rng, reweigh, drops);
                    if !repeats && !matches!(entry, LootEntry::Nothing) {
                        *weight = 0.0;
                    }
                }
            }
            Rule::Chances => {
                for (chance, entry) in self.reweighed(reweigh) {
                    let mut rng = rng.derive();
                    if rng.chance(chance) {
                        entry.roll_into(rng, reweigh, drops);
                    }
                }
            }
        }
    }
}

type Reweigh<'a, T> = &'a dyn Fn(&T, f32) -> f32;

impl<T: Clone> LootEntry<T> {
    fn roll_into(&self, mut rng: SeededRng, reweigh: Reweigh<T>, drops: &mut Vec<Loot<T>>) {
        let (item, quantity) = match self {
            Self::Nothing => return,
            Self::Table(table) => return table.roll_into(rng, reweigh, drops),
            Self::One(item) => (item, 1),
            Self::Many(item, quantity) => (item, count(&mut rng, quantity)),
        };
        if quantity > 0 {
            let item = item.clone();
            drops.push(Loot { item, quantity });
        }
    }
}

/// A number from the range. `Draw::int` is for `i32`, so both ends are moved down and back up.
fn count(rng: &mut SeededRng, range: &RangeInclusive<u32>) -> u32 {
    const HALF: u32 = 1 << 31;
    let down = |number: u32| number.wrapping_sub(HALF).cast_signed();
    let number = rng.int(down(*range.start())..=down(*range.end()));
    number.cast_unsigned().wrapping_add(HALF)
}

/// A table as a file has it: the same three ways to build one.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
enum Unchecked<T> {
    Pick(RangeInclusive<u32>, Vec<(f32, LootEntry<T>)>),
    PickDistinct(RangeInclusive<u32>, Vec<(f32, LootEntry<T>)>),
    Chances(Vec<(f32, LootEntry<T>)>),
}

#[cfg(feature = "serde")]
impl<T> TryFrom<Unchecked<T>> for LootTable<T> {
    type Error = LootTableError;

    fn try_from(table: Unchecked<T>) -> Result<Self, LootTableError> {
        match table {
            Unchecked::Pick(rolls, entries) => Self::pick(rolls, entries),
            Unchecked::PickDistinct(rolls, entries) => Self::pick_distinct(rolls, entries),
            Unchecked::Chances(entries) => Self::chances(entries),
        }
    }
}
