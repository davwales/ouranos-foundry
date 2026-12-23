//! Quests, objectives and achievements.
#![cfg_attr(all(feature = "bevy", feature = "serde"), doc = include_str!("../README.md"))]

mod def;
#[cfg(feature = "bevy")]
mod plugin;
mod quests;

pub use def::{BadQuest, QuestDef, QuestDefs, QuestDefsError};
#[cfg(feature = "bevy")]
pub use plugin::{QuestMessage, QuestsMut, QuestsPlugin, QuestsSystems};
pub use quests::{Progress, QuestReport, QuestReportKind, Quests};

/// What names a quest or a goal: an enum of the game's own, usually. Implemented for everything
/// that fits.
pub trait Id: Clone + Ord + core::fmt::Debug + Send + Sync + 'static {}

impl<T: Clone + Ord + core::fmt::Debug + Send + Sync + 'static> Id for T {}
