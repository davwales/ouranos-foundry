//! What hitboxes and projectiles find in a world of `avian3d`.
#![cfg(feature = "avian3d")]

use avian::prelude::{Collider, LinearVelocity};
pub use avian3d as avian;
use bevy_math::Vec3;
use ouranos_combat::CombatPlugin;

#[path = "physics/suite.rs"]
mod suite;

fn plugin() -> CombatPlugin<&'static str, suite::Team> {
    CombatPlugin::new_3d()
}

fn ball(radius: f32) -> Collider {
    Collider::sphere(radius)
}

/// As wide as this along X, and 100 along the rest.
fn slab(width: f32) -> Collider {
    Collider::cuboid(width, 100.0, 100.0)
}

/// Along X.
fn velocity(speed: f32) -> LinearVelocity {
    LinearVelocity(Vec3::X * speed)
}
