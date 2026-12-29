use bevy_ecs::prelude::*;
use bevy_math::{Mat3, Vec3};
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
    /// How far it extends around its origin, or around its [`InteractionArea`] if it has one. Reach
    /// is measured to its edge.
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
    pub(crate) enabled: bool,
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
            enabled: true,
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

    /// Whether it can use anything. [`InteractorMut::set_enabled`](crate::InteractorMut::set_enabled)
    /// turns it off and on.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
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

    /// How far away it is, from edge to edge and from middle to middle, if that is within reach.
    pub(crate) fn distance_to(
        &self,
        from: &Extent,
        interactable: &Interactable,
        at: &Extent,
    ) -> Option<(f32, f32)> {
        let mut between = (at.center - from.center).abs();
        if self.flat {
            between.z = 0.0;
        }
        let gap = (between - from.half_size - at.half_size).max(Vec3::ZERO);
        let distance = (gap.length() - interactable.radius).max(0.0);
        (distance <= self.reach).then_some((distance, between.length()))
    }
}

/// Goes on an [`Interactable`] or an [`Interactor`] that is a box and not a point, such as a tall
/// door. Reach is measured from the edge of one to the edge of the other.
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq)]
#[reflect(Component, Default)]
pub struct InteractionArea {
    /// Where its middle is, from the origin of the entity.
    pub center: Vec3,
    /// How wide, high and deep it is. In 2D the depth is not used.
    pub size: Vec3,
}

/// Where something is and how far it extends, in the world.
pub(crate) struct Extent {
    center: Vec3,
    half_size: Vec3,
}

impl Extent {
    /// The upright box around an area that turned with its entity.
    pub(crate) fn new(at: &GlobalTransform, area: Option<&InteractionArea>) -> Self {
        let Some(area) = area else {
            return Self {
                center: at.translation(),
                half_size: Vec3::ZERO,
            };
        };
        // Shrunk to nothing it has none, and would be in reach of everyone.
        let rotation = Some(at.rotation()).filter(|rotation| rotation.is_finite());
        let turned = Mat3::from_quat(rotation.unwrap_or_default());
        let half = area.size / 2.0;
        Self {
            center: at.translation() + turned * area.center,
            half_size: turned.x_axis.abs() * half.x
                + turned.y_axis.abs() * half.y
                + turned.z_axis.abs() * half.z,
        }
    }
}

/// Goes on an [`Interactor`] to say yourself what it means: what a ray from the camera hits, or
/// what is under the mouse. Its reach is not used then, and nothing else can be focused.
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
pub struct LooksAt(pub Option<Entity>);

/// Goes on an [`Interactor`] to say what it is after: what the player clicked on. That is focused
/// before anything else, whatever the priorities, but only once it is in reach.
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Component, Default)]
pub struct Wants(pub Option<Entity>);
