//! Camera follow, bounds and shake, in 2D and 3D.
#![doc = include_str!("../README.md")]

mod follow;
mod plugin;
mod shake;

pub use follow::{CameraBounds, CameraFollow, CameraPixelSnap, LookAhead};
pub use plugin::{CameraRigPlugin, CameraRigSystems};
pub use shake::{CameraShake, ShakeStrength};
