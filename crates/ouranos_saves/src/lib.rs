//! Save slots that survive crashes and updates.
#![cfg_attr(feature = "bevy", doc = include_str!("../README.md"))]

mod data;
mod error;
mod files;
mod slots;
mod writer;

pub use data::SaveData;
pub use error::SaveError;
pub use slots::{FinishedSave, LoadedSave, SaveHeader, SaveSlots};
