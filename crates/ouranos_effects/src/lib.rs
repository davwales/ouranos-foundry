//! Timed effects that stack, tick and wear off.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod def;
mod effects;
#[cfg(feature = "bevy")]
mod plugin;

pub use def::{BadEffect, EffectDef, EffectDefs, EffectDefsError, Lasts, Stacking};
pub use effects::{ActiveEffect, Apply, EffectReport, EffectReportKind, Effects};
#[cfg(feature = "bevy")]
pub use plugin::{EffectMessage, EffectsMut, EffectsPlugin, EffectsSystems};

/// What names an effect: an enum of the game's own, usually. Implemented for everything that fits.
pub trait EffectId: Clone + Ord + core::fmt::Debug + Send + Sync + 'static {}

impl<K: Clone + Ord + core::fmt::Debug + Send + Sync + 'static> EffectId for K {}
