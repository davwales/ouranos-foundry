//! Weighted, nested loot tables.
#![cfg_attr(feature = "serde", doc = include_str!("../README.md"))]

mod error;
mod table;

pub use error::LootTableError;
pub use table::{Loot, LootEntry, LootTable};
