//! Damage, healing, death and revival.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod health;
#[cfg(feature = "bevy")]
mod plugin;
mod regeneration;

pub use health::{Health, HealthReport};
#[cfg(feature = "bevy")]
pub use plugin::{HealthMessage, HealthMut, HealthMutBy, HealthPlugin};
pub use regeneration::Regeneration;
