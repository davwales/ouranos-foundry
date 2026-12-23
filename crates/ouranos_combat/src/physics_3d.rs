//! What is special about 3D.

pub(crate) use avian3d as avian;
use bevy_math::{Dir3, Vec3};

// The two crates have the same names for everything, but share no types.
#[allow(clippy::duplicate_mod)]
#[path = "physics.rs"]
pub(crate) mod physics;

/// Which way, and how far. Any way will do when it is nowhere.
fn split(way: Vec3) -> (Dir3, f32) {
    Dir3::new_and_length(way).unwrap_or((Dir3::X, 0.0))
}

fn to_avian(way: Vec3) -> Vec3 {
    way
}

fn to_3d(point: Vec3) -> Vec3 {
    point
}
