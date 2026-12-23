//! Cooldowns, charges, held abilities and loadouts.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod abilities;
mod cooldown;
mod def;
#[cfg(feature = "bevy")]
mod plugin;

pub use abilities::{Abilities, AbilityReport, AbilityReportKind, GrantedAbility, Refusal, free};
pub use cooldown::Cooldown;
pub use def::{AbilityDef, AbilityDefs, AbilityDefsError, BadAbility, HoldCost, HoldDef};
#[cfg(feature = "bevy")]
pub use plugin::{AbilitiesMut, AbilitiesPlugin, AbilitiesSystems, AbilityMessage};

/// What names an ability: an enum of the game's own, usually. Implemented for everything that
/// fits.
pub trait AbilityId: Clone + Ord + core::fmt::Debug + Send + Sync + 'static {}

impl<K: Clone + Ord + core::fmt::Debug + Send + Sync + 'static> AbilityId for K {}

/// What names a slot: another enum of the game's own. Its values are all the slots there are.
/// Implemented for everything that fits.
pub trait SlotId: Clone + PartialEq + Send + Sync + 'static {}

impl<S: Clone + PartialEq + Send + Sync + 'static> SlotId for S {}
