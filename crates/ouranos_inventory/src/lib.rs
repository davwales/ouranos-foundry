//! Slots that hold stacks of items.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod def;
mod inventory;
#[cfg(feature = "bevy")]
mod plugin;

pub use def::{BadItem, ItemDef, ItemDefs, ItemDefsError};
pub use inventory::{Inventory, InventoryReport, SlotRule, Stack};
#[cfg(feature = "bevy")]
pub use plugin::{InventoryMessage, InventoryMut, InventoryPlugin};

/// What names an item: an enum of the game's own, usually. Implemented for everything that fits.
pub trait ItemId: Clone + Ord + core::fmt::Debug + Send + Sync + 'static {}

impl<K: Clone + Ord + core::fmt::Debug + Send + Sync + 'static> ItemId for K {}
