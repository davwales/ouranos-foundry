use bevy_ecs::prelude::*;
use bevy_math::{EulerRot, FloatExt, Quat, Vec2, Vec3};
use bevy_reflect::prelude::*;
use bevy_transform::components::Transform;
use ouranos_rng::{Draw, SeededRng};

/// Keeps the shake apart from anything else the game does with the same seed.
const SALT: u64 = 6900;

/// Shakes a camera when it is given trauma: [`add_trauma`](Self::add_trauma) on a hit or an
/// explosion. The shake is the trauma squared, so small knocks hardly show and big ones fade out
/// gently.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component)]
#[require(Transform, Shaken)]
pub struct CameraShake {
    /// How shaken the camera is now, from 0 to 1.
    pub trauma: f32,
    /// How much trauma goes in a second.
    pub decay: f32,
    /// How far it moves the camera sideways and up at full trauma, in world units.
    pub max_offset: Vec2,
    /// How far it turns the camera at full trauma, in radians. A `Camera2d` only rolls. Others also
    /// pitch and yaw.
    pub max_rotation: f32,
    /// How many times a second the shake heads somewhere else.
    pub frequency: f32,
    /// The same seed gives the same shake.
    pub seed: u64,
}

impl CameraShake {
    /// Waits for trauma, of which it loses 1 a second.
    #[must_use]
    pub fn new(max_offset: Vec2, max_rotation: f32) -> Self {
        Self {
            trauma: 0.0,
            decay: 1.0,
            max_offset,
            max_rotation,
            frequency: 20.0,
            seed: 0,
        }
    }

    /// Shakes it more, up to a trauma of 1. A light hit is about 0.2, and a big explosion 0.6 or
    /// more. A negative amount calms it down.
    pub fn add_trauma(&mut self, amount: f32) {
        self.trauma = unit(self.trauma + amount);
    }

    /// Lets time pass, and tells how the camera is moved and turned at the end of it.
    pub(crate) fn advance(&mut self, shaken: &mut Shaken, dt: f64) -> (Vec3, Vec3) {
        self.trauma = unit(self.trauma - self.decay.max(0.0) * dt as f32);
        let steps = f64::from(self.frequency.max(0.0)) * dt;
        if steps.is_finite() {
            shaken.steps += steps;
        }

        let amount = self.trauma * self.trauma;
        let [x, y, pitch, yaw, roll] =
            [0, 1, 2, 3, 4].map(|axis| noise(self.seed, axis, shaken.steps) * amount);
        (
            (Vec2::new(x, y) * self.max_offset).extend(0.0),
            Vec3::new(pitch, yaw, roll) * self.max_rotation,
        )
    }
}

/// How strong every [`CameraShake`] is, for a setting of the player: 1 is as designed, 0.5 moves
/// the camera half as far for just as long, and 0 doesn't move it at all.
#[derive(Resource, Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(Resource, Default)]
pub struct ShakeStrength(pub f32);

impl Default for ShakeStrength {
    fn default() -> Self {
        Self(1.0)
    }
}

/// What a [`CameraShake`] remembers from one frame to the next.
#[derive(Component, Default)]
pub(crate) struct Shaken {
    /// How far along the noise it is.
    steps: f64,
    /// The camera before and after it was shaken.
    added: Option<(Transform, Transform)>,
}

impl Shaken {
    /// Moves the camera in its own space, and remembers how to undo that.
    pub fn shake(&mut self, camera: &mut Mut<Transform>, offset: Vec3, turn: Vec3) {
        let still = **camera;
        let turn = Quat::from_euler(EulerRot::XYZ, turn.x, turn.y, turn.z);
        let shaking = Transform {
            translation: still.translation + still.rotation * offset,
            rotation: still.rotation * turn,
            ..still
        };
        if shaking != still && shaking.is_finite() {
            **camera = shaking;
            self.added = Some((still, shaking));
        }
    }

    /// Puts the camera back.
    pub fn undo(&mut self, camera: &mut Mut<Transform>) {
        let Some((still, shaking)) = self.added.take() else {
            return;
        };
        if **camera == shaking {
            **camera = still;
        } else {
            // Something else moved it in the meantime, and that has to stay.
            camera.translation += still.translation - shaking.translation;
            camera.rotation =
                (camera.rotation * shaking.rotation.inverse() * still.rotation).normalize();
        }
    }
}

/// From 0 to 1, and 0 for what is not a number.
fn unit(value: f32) -> f32 {
    if value > 0.0 { value.min(1.0) } else { 0.0 }
}

/// A random value from -1 to 1 at every whole step, with a smooth curve between them.
fn noise(seed: u64, axis: i32, steps: f64) -> f32 {
    let step = steps.floor();
    let value = |step: f64| SeededRng::for_coords(seed, step as i32, axis, SALT).between(-1.0, 1.0);
    let t = (steps - step) as f32;
    value(step).lerp(value(step + 1.0), t * t * (3.0 - 2.0 * t))
}
