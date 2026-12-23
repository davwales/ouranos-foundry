use bevy_app::{AnimationSystems, App, First, Plugin, PostUpdate};
use bevy_camera::{Camera2d, CameraUpdateSystems, Projection};
use bevy_ecs::prelude::*;
use bevy_math::Vec3;
use bevy_time::Time;
use bevy_transform::TransformSystems;
use bevy_transform::components::{GlobalTransform, Transform};

use crate::follow::Following;
use crate::shake::Shaken;
use crate::{CameraBounds, CameraFollow, CameraPixelSnap, CameraShake, LookAhead, ShakeStrength};

/// Moves every camera that has a [`CameraFollow`], [`CameraBounds`] or [`CameraShake`].
///
/// It does so in `PostUpdate`, just before the transforms of the frame are final. The target is
/// where it will be drawn by then, also when its movement in fixed steps is interpolated.
pub struct CameraRigPlugin;

impl Plugin for CameraRigPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<CameraFollow>()
            .register_type::<LookAhead>()
            .register_type::<CameraBounds>()
            .register_type::<CameraPixelSnap>()
            .register_type::<CameraShake>()
            .register_type::<ShakeStrength>()
            .init_resource::<ShakeStrength>()
            .add_systems(First, undo_shake.in_set(CameraRigSystems))
            .add_systems(
                PostUpdate,
                (move_cameras, shake)
                    .chain()
                    .in_set(CameraRigSystems)
                    // These move the target, and change the size of the view.
                    .after(AnimationSystems)
                    .after(CameraUpdateSystems)
                    .before(TransformSystems::Propagate),
            );
    }
}

/// Where cameras are moved: in `PostUpdate` first the follow, then the bounds, then the shake. In
/// `First` the shake of the last frame is taken away again.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CameraRigSystems;

fn undo_shake(mut cameras: Query<(&mut Transform, &mut Shaken)>) {
    for (mut transform, mut shaken) in &mut cameras {
        shaken.undo(&mut transform);
    }
}

fn move_cameras(
    time: Res<Time>,
    mut cameras: Query<
        (
            Entity,
            Option<(&mut CameraFollow, &mut Following)>,
            Option<&CameraBounds>,
            Option<&CameraPixelSnap>,
            Option<&Projection>,
            Has<Camera2d>,
        ),
        Or<(With<CameraFollow>, With<CameraBounds>)>,
    >,
    mut transforms: Query<&mut Transform>,
    parents: Query<&ChildOf>,
) {
    for (camera, mut follow, bounds, pixels, projection, flat) in &mut cameras {
        let parent = match parents.get(camera) {
            Ok(child) => in_world(child.parent(), &transforms, &parents),
            Err(_) => Some(GlobalTransform::IDENTITY),
        };
        let (Some(parent), Some(at)) = (parent, in_world(camera, &transforms, &parents)) else {
            continue;
        };
        let now = at.translation();

        if let Some((follow, state)) = &mut follow
            && follow.is_added()
        {
            // What it remembers is from before it was removed.
            **state = Following::default();
        }
        let rounding = follow
            .as_ref()
            .map_or(Vec3::ZERO, |(_, state)| state.rounding);
        let from = now - rounding;
        let mut position = from;
        let mut target = None;
        if let Some((follow, state)) = &mut follow {
            target = in_world(follow.target, &transforms, &parents)
                .map(|target| target.translation())
                .filter(|target| target.is_finite());
            if let Some(target) = target {
                // That a snap is done is no news to the game.
                let follow = follow.bypass_change_detection();
                position = state.advance(follow, from, target, time.delta_secs_f64());
            }
        }
        if flat {
            position.z = from.z;
        }

        let (view_min, view_max) = view(projection, &at);
        let keep = |position| {
            bounds.map_or(position, |bounds| {
                bounds.nearest(position, view_min, view_max)
            })
        };
        position = keep(position);
        if !position.is_finite() {
            continue;
        }

        let mut drawn = position;
        if let Some(pixels) = pixels {
            if let Some(target) = target {
                drawn = keep(target + pixels.round(position - target));
                drawn.z = position.z;
            }
            // Along an axis on which the camera is at rest, such as when the target is inside the
            // dead zone, it would only tremble.
            drawn = Vec3::select(position.cmpeq(from), now, drawn);
        }
        if let Some((_, state)) = &mut follow {
            state.rounding = drawn - position;
        }
        if drawn != now
            && let Ok(mut transform) = transforms.get_mut(camera)
        {
            let translation = parent.affine().inverse().transform_point3(drawn);
            if translation.is_finite() {
                transform.translation = translation;
            }
        }
    }
}

fn shake(
    time: Res<Time>,
    strength: Res<ShakeStrength>,
    mut cameras: Query<(
        &mut CameraShake,
        &mut Shaken,
        &mut Transform,
        Option<&CameraPixelSnap>,
        Has<Camera2d>,
    )>,
) {
    let strength = if strength.0.is_finite() {
        strength.0.max(0.0)
    } else {
        0.0
    };
    for (mut shake, mut shaken, mut transform, pixels, flat) in &mut cameras {
        // Read first, or a camera would count as changed when nothing shakes it.
        if shake.trauma <= 0.0 {
            continue;
        }
        let shake = shake.bypass_change_detection();
        let (offset, mut turn) = shake.advance(&mut shaken, time.delta_secs_f64());
        let mut offset = offset * strength;
        if let Some(pixels) = pixels {
            offset = pixels.round(offset);
        }
        if flat {
            turn *= Vec3::Z;
        }
        shaken.shake(&mut transform, offset, turn * strength);
    }
}

/// How far a camera sees around itself, along the axes of the world. For an orthographic camera this
/// is the edge of the view. A perspective one sees everything from a single point.
fn view(projection: Option<&Projection>, camera: &GlobalTransform) -> (Vec3, Vec3) {
    let mut corners = projection
        .into_iter()
        .flat_map(|projection| projection.get_frustum_corners(0.0, 0.0))
        .map(|corner| Vec3::from(camera.affine().transform_vector3a(corner)));
    let first = corners.next().unwrap_or(Vec3::ZERO);
    corners.fold((first, first), |(min, max), corner| {
        (min.min(corner), max.max(corner))
    })
}

/// Where something is now. Its `GlobalTransform` is still that of the last frame.
fn in_world(
    entity: Entity,
    transforms: &Query<&mut Transform>,
    parents: &Query<&ChildOf>,
) -> Option<GlobalTransform> {
    let mut at = GlobalTransform::from(*transforms.get(entity).ok()?);
    for parent in parents.iter_ancestors(entity) {
        at = *transforms.get(parent).ok()? * at;
    }
    Some(at)
}
