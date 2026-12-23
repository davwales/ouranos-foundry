//! Hitboxes, teams and projectiles, on Avian physics.
#![cfg_attr(all(feature = "avian2d", feature = "avian3d"), doc = include_str!("../README.md"))]

mod combat;
mod components;
#[cfg(feature = "avian2d")]
mod physics_2d;
#[cfg(feature = "avian3d")]
mod physics_3d;
mod plugin;

pub use combat::{CombatMessage, CombatMut, Contact, Hit};
pub use components::{CombatRoot, Hitbox, Hurtbox, Projectile};
pub use plugin::{CombatPlugin, CombatSystems};

/// What a hit carries: damage, its type, knockback. Implemented for everything that fits.
pub trait Payload: Clone + Send + Sync + 'static {}

impl<P: Clone + Send + Sync + 'static> Payload for P {}

/// Who fights on whose side: an enum of the game's own. Implemented for everything that fits.
pub trait Team: PartialEq + Send + Sync + 'static {}

impl<T: PartialEq + Send + Sync + 'static> Team for T {}
