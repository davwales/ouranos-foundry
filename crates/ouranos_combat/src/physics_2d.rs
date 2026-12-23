//! What is special about 2D.

pub(crate) use avian2d as avian;
use bevy_math::{Dir2, Vec2, Vec3};

#[path = "physics.rs"]
pub(crate) mod physics;

/// Which way, and how far. Any way will do when it is nowhere.
fn split(way: Vec3) -> (Dir2, f32) {
    Dir2::new_and_length(to_avian(way)).unwrap_or((Dir2::X, 0.0))
}

fn to_avian(way: Vec3) -> Vec2 {
    way.truncate()
}

fn to_3d(point: Vec2) -> Vec3 {
    point.extend(0.0)
}
