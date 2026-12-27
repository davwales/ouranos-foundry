use core::fmt;
use std::collections::BTreeMap;
use std::error::Error;

use crate::ItemId;

/// The rules of one item. By default, a slot holds one of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct ItemDef {
    /// The most of it that fit in one slot. `None` is no limit.
    pub stack: Option<u32>,
}

impl ItemDef {
    /// An item that needs a slot for each one, such as a sword.
    #[must_use]
    pub fn single() -> Self {
        Self::stacks_to(1)
    }

    /// An item of which this many fit in one slot.
    #[must_use]
    pub fn stacks_to(most: u32) -> Self {
        Self { stack: Some(most) }
    }

    /// An item of which any number fits in one slot, such as gold.
    #[must_use]
    pub fn unlimited() -> Self {
        Self { stack: None }
    }

    fn check(self) -> Result<(), BadItem> {
        match self.stack {
            Some(0) => Err(BadItem::NoStack),
            _ => Ok(()),
        }
    }
}

impl Default for ItemDef {
    fn default() -> Self {
        Self::single()
    }
}

/// The rules of every item in the game, by id.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "BTreeMap<K, ItemDef>",
        bound(deserialize = "K: ItemId + serde::Deserialize<'de>")
    )
)]
pub struct ItemDefs<K: ItemId> {
    defs: BTreeMap<K, ItemDef>,
}

impl<K: ItemId> ItemDefs<K> {
    /// Checks and collects the rules.
    ///
    /// # Errors
    ///
    /// When an id comes twice, or none of an item would fit in a slot.
    pub fn new(defs: impl IntoIterator<Item = (K, ItemDef)>) -> Result<Self, ItemDefsError<K>> {
        let mut checked = BTreeMap::new();
        for (id, def) in defs {
            let problem = def.check().err();
            let twice = checked.insert(id.clone(), def).is_some();
            if let Some(problem) = problem.or(twice.then_some(BadItem::Twice)) {
                return Err(ItemDefsError { id, problem });
            }
        }

        Ok(Self { defs: checked })
    }

    /// The rules of one item.
    #[must_use]
    pub fn get(&self, id: &K) -> Option<&ItemDef> {
        self.defs.get(id)
    }

    /// Every item, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &ItemDef)> {
        self.defs.iter()
    }
}

impl<K: ItemId> TryFrom<BTreeMap<K, ItemDef>> for ItemDefs<K> {
    type Error = ItemDefsError<K>;

    fn try_from(defs: BTreeMap<K, ItemDef>) -> Result<Self, Self::Error> {
        Self::new(defs)
    }
}

/// Which item has rules that make no sense, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDefsError<K> {
    /// The item.
    pub id: K,
    /// What is wrong with it.
    pub problem: BadItem,
}

/// What can be wrong with the rules of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadItem {
    /// Not even one of it fits in a slot.
    NoStack,
    /// There are two items with this id.
    Twice,
}

impl<K: fmt::Debug> fmt::Display for ItemDefsError<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "item {:?} ", self.id)?;
        match self.problem {
            BadItem::NoStack => write!(f, "can't have stacks of 0"),
            BadItem::Twice => write!(f, "is defined twice"),
        }
    }
}

impl<K: fmt::Debug> Error for ItemDefsError<K> {}
