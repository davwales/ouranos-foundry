//! What hitboxes and projectiles find in a world of `avian2d`.
#![cfg(feature = "avian2d")]

use avian::prelude::{Collider, LinearVelocity};
pub use avian2d as avian;
use bevy_math::Vec2;
use ouranos_combat::CombatPlugin;

#[path = "physics/suite.rs"]
mod suite;

fn plugin() -> CombatPlugin<&'static str, suite::Team> {
    CombatPlugin::new_2d()
}

fn ball(radius: f32) -> Collider {
    Collider::circle(radius)
}

/// As wide as this along X, and 100 along the rest.
fn slab(width: f32) -> Collider {
    Collider::rectangle(width, 100.0)
}

/// Along X.
fn velocity(speed: f32) -> LinearVelocity {
    LinearVelocity(Vec2::X * speed)
}
