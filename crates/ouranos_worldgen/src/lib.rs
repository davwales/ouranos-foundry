//! Seeded worlds, planned once and built in chunks.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod grid;
mod index;
mod plan;
mod rules;
#[cfg(feature = "bevy")]
mod stream;

pub use grid::{BadGrid, ChunkGrid, ChunkPos};
pub use plan::{Region, Road, Town, WorldPlan};
pub use rules::{BadRules, BiomeRules, WorldRules};
#[cfg(feature = "bevy")]
pub use stream::{
    ChunkLoader, ChunkMessage, ChunkMessageKind, ChunkWorld, Chunks, CurrentWorld, WorldgenPlugin,
    WorldgenSystems,
};
