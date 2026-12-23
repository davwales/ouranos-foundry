//! What the player can use, and which one they mean.
#![doc = include_str!("../README.md")]

mod components;
mod plugin;

pub use components::{Interactable, Interactor, LooksAt};
pub use plugin::{
    InteractionKind, InteractionMessage, InteractionPlugin, InteractionSystems, InteractorMut,
};
