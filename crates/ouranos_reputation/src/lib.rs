//! Standing with factions, and how it spreads.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod def;
#[cfg(feature = "bevy")]
mod plugin;
mod reputation;

pub use def::{BadScope, ReputationDefs, ReputationDefsError, ScopeDef, TiersError};
#[cfg(feature = "bevy")]
pub use plugin::{ReputationMessage, ReputationMut, ReputationPlugin};
pub use reputation::{Reputation, ReputationReport};

/// What names a scope, which is anything with an opinion: an enum of the game's own, usually.
/// Implemented for everything that fits.
pub trait ReputationId: Clone + Ord + core::fmt::Debug + Send + Sync + 'static {}

impl<K: Clone + Ord + core::fmt::Debug + Send + Sync + 'static> ReputationId for K {}

/// What names a tier: an enum of the game's own, from the worst to the best. Implemented for
/// everything that fits.
pub trait ReputationTier: Copy + Ord + core::fmt::Debug + Send + Sync + 'static {}

impl<T: Copy + Ord + core::fmt::Debug + Send + Sync + 'static> ReputationTier for T {}
