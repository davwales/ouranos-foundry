//! Numbers with modifiers.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod def;
mod modifier;
#[cfg(feature = "bevy")]
mod plugin;
mod stats;

pub use def::{BadStat, StatDef, StatDefs, StatDefsError};
pub use modifier::{Change, Modifier};
#[cfg(feature = "bevy")]
pub use plugin::{StatMessage, StatsMut, StatsPlugin};
pub use stats::{StatReport, Stats};

/// What names a stat: an enum of the game's own, usually. Implemented for everything that fits.
pub trait StatId: Clone + Ord + core::fmt::Debug + Send + Sync + 'static {}

impl<K: Clone + Ord + core::fmt::Debug + Send + Sync + 'static> StatId for K {}

/// What gives modifiers: a gear slot, an effect, a talent. Implemented for everything that fits.
pub trait StatSource: Clone + PartialEq + Send + Sync + 'static {}

impl<S: Clone + PartialEq + Send + Sync + 'static> StatSource for S {}
