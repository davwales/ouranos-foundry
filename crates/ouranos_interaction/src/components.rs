use bevy_ecs::prelude::*;
use bevy_math::Vec3;
use bevy_reflect::prelude::*;
use bevy_transform::components::{GlobalTransform, Transform};

/// Something that can be used: a door, a chest, someone to talk to.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component, Default)]
#[require(Transform)]
pub struct Interactable {
    /// Whether it can be used at all. Turn it off when a chest is empty.
    pub enabled: bool,
    /// Of everything in reach, the highest is focused. The nearest comes second.
    pub priority: i32,
    /// How long the button has to be held. 0 is a press.
    pub hold: f64,
    /// How far it extends around its origin. Reach is measured to its edge.
    pub radius: f32,
}

impl Default for Interactable {
    fn default() -> Self {
        Self {
            enabled: true,
            priority: 0,
            hold: 0.0,
            radius: 0.0,
        }
    }
}

/// Someone who can use an [`Interactable`]: the player, usually. Focuses one at a time.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component)]
#[require(Transform)]
pub struct Interactor {
    reach: f32,
    flat: bool,
    pub(crate) focused: Option<Entity>,
    pub(crate) hold: Option<Hold>,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hold {
    pub held: f64,
    pub needed: f64,
}

impl Interactor {
    /// Reaches this far across the X and Y axes. Z is only the drawing order.
    #[must_use]
    pub fn new_2d(reach: f32) -> Self {
        Self {
            reach,
            flat: true,
            focused: None,
            hold: None,
        }
    }

    /// Reaches this far in every direction.
    #[must_use]
    pub fn new_3d(reach: f32) -> Self {
        Self {
            flat: false,
            ..Self::new_2d(reach)
        }
    }

    /// What pressing the button would use.
    #[must_use]
    pub fn focused(&self) -> Option<Entity> {
        self.focused
    }

    /// How far a hold has come, from 0 to 1. `None` when nothing is being held.
    #[must_use]
    pub fn hold_progress(&self) -> Option<f32> {
        self.hold
            .map(|hold| (hold.held / hold.needed).min(1.0) as f32)
    }

    /// How far away it is, if that is within reach.
    pub(crate) fn distance_to(
        &self,
        from: &GlobalTransform,
        interactable: &Interactable,
        at: &GlobalTransform,
    ) -> Option<f32> {
        let mut between = at.translation() - from.translation();
        if self.flat {
            between *= Vec3::new(1.0, 1.0, 0.0);
        }
        let distance = (between.length() - interactable.radius).max(0.0);
        (distance <= self.reach).then_some(distance)
    }
}

/// Goes on an [`Interactor`] to say yourself what it means: what a ray from the camera hits, or
/// what is under the mouse. Its reach is not used then, and nothing else can be focused.
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
pub struct LooksAt(pub Option<Entity>);
