//! Random numbers that are the same for the same seed, on every machine and in every version.
#![doc = include_str!("../README.md")]

mod draw;
mod seeded;

pub use draw::Draw;
pub use seeded::SeededRng;
