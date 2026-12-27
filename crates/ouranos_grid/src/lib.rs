//! Walking from cell to cell, never two in one.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod path;
#[cfg(feature = "bevy")]
mod plugin;
mod walker;

pub use path::Pathfinder;
#[cfg(feature = "bevy")]
pub use plugin::{GridMap, GridPlugin, GridSystems, WalkMessage, WalkerMut};
pub use walker::{WalkReport, Walker, advance};

/// A cell in an order, for a map or a set.
type Key = (i32, i32);

fn key(cell: glam::IVec2) -> Key {
    (cell.x, cell.y)
}
