use core::f64::consts::LN_2;

use bevy_ecs::prelude::*;
use bevy_math::{Rect, Vec3};
use bevy_reflect::prelude::*;
use bevy_transform::components::Transform;

/// Moves a camera after a target. It never turns the camera.
///
/// On a `Camera2d` it leaves Z alone, because that is only the drawing order.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component)]
#[require(Transform, Following)]
pub struct CameraFollow {
    /// Who to follow. Change it, and the camera glides to the new one. When it is gone, the camera
    /// stays where it is.
    pub target: Entity,
    /// Where the camera comes to rest, seen from the target, along the axes of the world.
    pub offset: Vec3,
    /// The seconds in which the camera covers half of the distance it has left. 0 locks it on.
    pub half_life: f64,
    /// How far the target can move from its resting place in the view, to either side along each
    /// axis, before the camera follows. An infinite axis is never followed.
    pub dead_zone: Vec3,
    /// Shows more of what the target is moving towards.
    pub look_ahead: Option<LookAhead>,
    /// Puts the camera on its target in this frame, without gliding. It is on to begin with, and
    /// goes off by itself. Turn it on again when the target teleports.
    pub snap: bool,
}

impl CameraFollow {
    /// Starts on the target and follows it smoothly, without a dead zone or looking ahead.
    #[must_use]
    pub fn new(target: Entity) -> Self {
        Self {
            target,
            offset: Vec3::ZERO,
            half_life: 0.1,
            dead_zone: Vec3::ZERO,
            look_ahead: None,
            snap: true,
        }
    }
}

/// How a [`CameraFollow`] leads a target that moves. The velocity is measured, so it doesn't matter
/// what moves the target.
#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
pub struct LookAhead {
    /// How many seconds of the target's velocity to lead by, along each axis of the world.
    pub seconds: Vec3,
    /// The most the lead changes in a second, in world units. It keeps a dash or a jolt from
    /// throwing the view, so think twice before you make it infinite.
    pub speed: f32,
    /// The seconds in which the lead covers half of what it still has to change, for a soft start
    /// and stop. At 0 it changes at exactly `speed`, and then holds.
    pub half_life: f64,
}

/// Keeps what the camera shows inside a box, or in its middle when the box is smaller than that.
///
/// That is the whole view of an orthographic camera, such as a `Camera2d`. How much a perspective
/// camera shows depends on the distance, so for that one it is the camera itself.
#[derive(Component, Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(Component)]
#[require(Transform)]
pub struct CameraBounds {
    /// The lowest corner, in world units.
    pub min: Vec3,
    /// The highest corner. An axis without a limit is infinite.
    pub max: Vec3,
}

impl CameraBounds {
    /// A box without a limit on Z: a level seen by a `Camera2d`.
    #[must_use]
    pub fn new_2d(level: Rect) -> Self {
        Self {
            min: level.min.extend(f32::NEG_INFINITY),
            max: level.max.extend(f32::INFINITY),
        }
    }

    /// The nearest place where a view that reaches from `view_min` to `view_max` around it fits.
    pub(crate) fn nearest(&self, position: Vec3, view_min: Vec3, view_max: Vec3) -> Vec3 {
        let low = self.min - view_min;
        let high = self.max - view_max;
        let inside = position.max(low).min(high);
        Vec3::select(low.cmpgt(high), (low + high) / 2.0, inside)
    }
}

/// For pixel art: keeps a moving camera a whole number of pixels from its target, and shakes in
/// whole pixels. Holds the size of a pixel in world units, which is usually 1.
///
/// Without it the target wobbles on the ground while the camera glides, because the two are rounded
/// to pixels at different moments.
#[derive(Component, Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(Component)]
pub struct CameraPixelSnap(pub f32);

impl CameraPixelSnap {
    pub(crate) fn round(self, distance: Vec3) -> Vec3 {
        if self.0 > 0.0 && self.0.is_finite() {
            (distance / self.0).round() * self.0
        } else {
            distance
        }
    }
}

/// What a [`CameraFollow`] remembers from one frame to the next.
#[derive(Component, Default)]
pub(crate) struct Following {
    /// The target, and where it was.
    last: Option<(Entity, Vec3)>,
    lead: Vec3,
    /// What rounding to pixels added to the position of the camera. It is taken out before the next
    /// move, or the camera would come to a halt short of its target.
    pub rounding: Vec3,
}

impl Following {
    /// Where the camera goes from `camera`, now that the target is at `target`.
    pub fn advance(
        &mut self,
        follow: &mut CameraFollow,
        camera: Vec3,
        target: Vec3,
        dt: f64,
    ) -> Vec3 {
        let last = self
            .last
            .replace((follow.target, target))
            .filter(|(entity, _)| *entity == follow.target && !follow.snap)
            .map(|(_, at)| at);
        if last.is_none() {
            self.lead = Vec3::ZERO;
        }
        if follow.snap {
            follow.snap = false;
            return target + follow.offset;
        }
        if dt <= 0.0 {
            return camera;
        }

        let last = last.unwrap_or(target);
        let last_lead = self.lead;
        self.lead = follow.look_ahead.map_or(Vec3::ZERO, |ahead| {
            ahead.lead(last_lead, (target - last) / dt as f32, dt)
        });

        let dead_zone = follow.dead_zone.max(Vec3::ZERO);
        let distance = |aim: Vec3| {
            let distance = aim + follow.offset - camera;
            distance - distance.max(-dead_zone).min(dead_zone)
        };
        let before = distance(last + last_lead);
        let now = distance(target + self.lead);

        // The target took the whole frame to get here. Going after it as if it had been here all
        // along gives another path for every frame rate, and judder when the frame rate varies.
        // This is where the camera ends up when both move all the time: `trail` is how far it stays
        // behind a target that keeps this up.
        let trail = (now - before) * (follow.half_life.max(0.0) / (dt * LN_2)) as f32;
        camera + now - trail - (before - trail) * remaining(follow.half_life, dt)
    }
}

impl LookAhead {
    fn lead(&self, lead: Vec3, velocity: Vec3, dt: f64) -> Vec3 {
        let goal = velocity * self.seconds;
        let eased = goal + (lead - goal) * remaining(self.half_life, dt);
        let lead = lead.move_towards(eased, self.speed.max(0.0) * dt as f32);
        if lead.is_finite() { lead } else { Vec3::ZERO }
    }
}

/// How much is left of a distance after `dt`, if half of it goes every `half_life`.
fn remaining(half_life: f64, dt: f64) -> f32 {
    if half_life > 0.0 {
        (-dt / half_life).exp2() as f32
    } else {
        0.0
    }
}
