//! Where a camera goes: following, bounds, whole pixels, and the order within a frame.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use bevy_app::prelude::*;
use bevy_app::{AnimationSystems, RunFixedMainLoop, RunFixedMainLoopSystems};
use bevy_camera::{
    Camera2d, CameraProjection, CameraUpdateSystems, OrthographicProjection, PerspectiveProjection,
    Projection,
};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_math::{Rect, Vec2, Vec3, vec2, vec3};
use bevy_time::{Fixed, Time, TimePlugin, TimeUpdateStrategy, Virtual};
use bevy_transform::prelude::*;
use ouranos_camera::{
    CameraBounds, CameraFollow, CameraPixelSnap, CameraRigPlugin, CameraRigSystems, LookAhead,
};

const START: Vec3 = vec3(500.0, 300.0, 0.0);
const FRAME: f64 = 1.0 / 60.0;

struct Scene {
    app: App,
    target: Entity,
    camera: Entity,
}

impl Scene {
    /// A target, and a camera that is locked on to it unless `change` says otherwise.
    fn new(change: impl FnOnce(&mut CameraFollow)) -> Self {
        Self::with(|_| {}, change)
    }

    /// `first` adds systems ahead of the plugin's, so that only what they say about order counts.
    fn with(first: impl FnOnce(&mut App), change: impl FnOnce(&mut CameraFollow)) -> Self {
        let mut app = App::new();
        first(&mut app);
        app.add_plugins((TimePlugin, TransformPlugin, CameraRigPlugin));
        // An order that only happens to be right today is an error.
        app.edit_schedule(PostUpdate, |schedule| {
            schedule.set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Error,
                ..Default::default()
            });
        });

        let target = app
            .world_mut()
            .spawn(Transform::from_translation(START))
            .id();
        let mut follow = CameraFollow {
            half_life: 0.0,
            ..CameraFollow::new(target)
        };
        change(&mut follow);
        let camera = app.world_mut().spawn(follow).id();
        let mut scene = Self {
            app,
            target,
            camera,
        };
        scene.frame(FRAME);
        scene
    }

    fn frame(&mut self, seconds: f64) {
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                seconds,
            )));
        self.app.update();
    }

    fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.frame(FRAME);
        }
    }

    fn insert(&mut self, bundle: impl Bundle) {
        self.app.world_mut().entity_mut(self.camera).insert(bundle);
    }

    fn follow(&mut self) -> Mut<'_, CameraFollow> {
        self.app.world_mut().get_mut(self.camera).unwrap()
    }

    fn place(&mut self, entity: Entity, at: Vec3) {
        self.app
            .world_mut()
            .get_mut::<Transform>(entity)
            .unwrap()
            .translation = at;
    }

    fn walk(&mut self, step: Vec3) {
        let at = self.at(self.target) + step;
        self.place(self.target, at);
    }

    fn at(&self, entity: Entity) -> Vec3 {
        self.app
            .world()
            .get::<Transform>(entity)
            .unwrap()
            .translation
    }

    fn camera(&self) -> Vec3 {
        self.at(self.camera)
    }

    /// Where the camera is, seen from its target.
    fn lead(&self) -> Vec3 {
        self.camera() - self.at(self.target)
    }

    /// Another target, 100 to the right of the first. The camera glides there.
    fn retarget(&mut self) {
        let at = Transform::from_translation(START + 100.0 * Vec3::X);
        let other = self.app.world_mut().spawn(at).id();
        self.follow().target = other;
        self.target = other;
    }
}

fn ahead(seconds: f32, speed: f32, half_life: f64) -> Option<LookAhead> {
    Some(LookAhead {
        seconds: vec3(seconds, 0.0, 0.0),
        speed,
        half_life,
    })
}

/// A view of 320 by 180, as Bevy keeps it for a window of that size.
fn view() -> OrthographicProjection {
    let mut projection = OrthographicProjection::default_2d();
    projection.update(320.0, 180.0);
    projection
}

fn level() -> CameraBounds {
    CameraBounds::new_2d(Rect::new(0.0, 0.0, 1000.0, 600.0))
}

fn assert_near(found: Vec3, expected: Vec3, within: f32) {
    assert!(
        (found - expected).abs().max_element() <= within,
        "{found} is not {expected}"
    );
}

// ---- Following ----

#[test]
fn it_starts_on_its_target_even_in_a_paused_game() {
    let mut scene = Scene::with(
        |app| {
            let mut time = Time::<Virtual>::default();
            time.pause();
            app.insert_resource(time);
        },
        |follow| {
            follow.half_life = 0.5;
            follow.dead_zone = Vec3::splat(50.0);
            follow.offset = vec3(0.0, 40.0, 0.0);
        },
    );
    assert_eq!(scene.camera(), vec3(500.0, 340.0, 0.0));
    assert!(!scene.follow().snap);
}

#[test]
fn half_of_the_distance_goes_every_half_life() {
    // What the arithmetic this comes from gives, at 60 frames a second and at 50.
    for (half_life, frame, expected) in [
        (
            0.1,
            FRAME,
            &[
                (1, 10.91013),
                (2, 20.629_951),
                (3, 29.289_326),
                (6, 50.0),
                (10, 68.501_98),
                (30, 96.875),
            ][..],
        ),
        (
            0.25,
            0.02,
            &[
                (1, 5.394_232),
                (2, 10.497_487),
                (5, 24.214_16),
                (20, 67.012_28),
                (50, 93.75),
            ],
        ),
    ] {
        let mut scene = Scene::new(|follow| follow.half_life = half_life);
        scene.retarget();
        for passed in 1..=50 {
            scene.frame(frame);
            if let Some((_, x)) = expected.iter().find(|(at, _)| *at == passed) {
                assert_near(scene.camera() - START, vec3(*x, 0.0, 0.0), 0.001);
            }
        }
    }
}

#[test]
fn a_half_life_of_0_locks_it_on() {
    let mut scene = Scene::new(|_| {});
    for _ in 0..10 {
        scene.walk(vec3(37.3, -12.1, 0.0));
        scene.frame(FRAME);
        assert_eq!(scene.lead(), Vec3::ZERO);
    }
}

#[test]
fn the_path_is_the_same_at_every_frame_rate() {
    // A target that runs, turns and jumps, for a camera that uses everything.
    let path = |time: f64| {
        let time = time as f32;
        vec3(200.0 * (2.0 * time).sin(), 80.0 * (5.0 * time).sin(), 0.0)
    };
    let film = |frames: &[f64]| {
        let mut scene = Scene::new(|follow| {
            follow.half_life = 0.15;
            follow.dead_zone = vec3(20.0, 30.0, 0.0);
            follow.look_ahead = ahead(0.3, 200.0, 0.1);
        });
        scene.place(scene.target, path(0.0));
        scene.follow().snap = true;
        scene.frame(FRAME);

        let mut time = 0.0;
        let mut places = Vec::new();
        for frame in frames.iter().cycle() {
            time += frame;
            scene.place(scene.target, path(time));
            scene.frame(*frame);
            if (time / 0.5 - (time / 0.5).round()).abs() < 1e-6 {
                places.push(scene.camera());
            }
            if places.len() == 8 {
                return places;
            }
        }
        unreachable!("the frames never end");
    };

    let smooth = film(&[0.001]);
    let furthest = smooth.iter().map(|at| at.x.abs()).fold(0.0, f32::max);
    assert!(furthest > 100.0, "it follows");
    for frames in [
        &[1.0 / 30.0][..],
        &[1.0 / 60.0],
        &[1.0 / 144.0],
        &[1.0 / 240.0],
        // Nor does it matter whether they are all as long.
        &[0.004, 0.021, 0.0125, 0.0125],
    ] {
        for (found, expected) in film(frames).into_iter().zip(&smooth) {
            assert_near(found, *expected, 0.2);
        }
    }
}

#[test]
fn a_target_that_moves_in_fixed_steps_stands_still_in_the_view() {
    #[derive(Component)]
    struct Steps(Vec3, Vec3);

    // 64 steps a second, drawn in between the way `bevy_transform_interpolation` does it, and at
    // the place where it does it.
    let interpolated = |app: &mut App| {
        app.add_systems(FixedUpdate, |mut bodies: Query<&mut Steps>| {
            for mut steps in &mut bodies {
                steps.0 = steps.1;
                steps.1 += vec3(5.0, 2.0, 0.0);
            }
        })
        .add_systems(
            RunFixedMainLoop,
            (|time: Res<Time<Fixed>>, mut bodies: Query<(&Steps, &mut Transform)>| {
                for (steps, mut transform) in &mut bodies {
                    transform.translation = steps.0.lerp(steps.1, time.overstep_fraction());
                }
            })
            .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
        );
    };

    for frames in [
        &[1.0 / 144.0][..],
        &[1.0 / 60.0],
        &[1.0 / 75.0],
        &[0.004, 0.011, 0.007, 0.019],
    ] {
        let mut scene = Scene::with(interpolated, |follow| {
            follow.half_life = 0.1;
            follow.look_ahead = ahead(0.2, 500.0, 0.1);
        });
        let target = scene.target;
        scene
            .app
            .world_mut()
            .entity_mut(target)
            .insert(Steps(START, START));

        let mut in_view = Vec::new();
        for (count, frame) in frames.iter().cycle().take(1000).enumerate() {
            scene.frame(*frame);
            if count >= 500 {
                in_view.push(scene.lead());
            }
        }
        for lead in &in_view {
            assert_near(*lead, in_view[0], 0.02);
        }
    }
}

#[test]
fn it_waits_until_the_target_leaves_the_dead_zone() {
    let mut scene = Scene::new(|follow| follow.dead_zone = vec3(30.0, 20.0, f32::INFINITY));
    scene.walk(vec3(25.0, -20.0, 70.0));
    scene.frame(FRAME);
    assert_eq!(scene.camera(), START);

    scene.walk(vec3(15.0, 0.0, 70.0));
    scene.frame(FRAME);
    assert_eq!(scene.camera(), START + 10.0 * Vec3::X);
}

#[test]
fn it_glides_to_the_edge_of_the_dead_zone() {
    let mut scene = Scene::new(|follow| {
        follow.half_life = 0.1;
        follow.dead_zone = Vec3::splat(30.0);
    });
    scene.retarget();
    for passed in 1..=60 {
        scene.frame(FRAME);
        let expected = [(1, 7.637_09), (6, 35.0), (30, 67.812_49), (60, 69.931_64)];
        if let Some((_, x)) = expected.iter().find(|(at, _)| *at == passed) {
            assert_near(scene.camera() - START, vec3(*x, 0.0, 0.0), 0.001);
        }
    }
}

#[test]
fn it_glides_on_from_where_something_else_puts_it() {
    let mut scene = Scene::new(|follow| follow.half_life = 0.1);
    scene.place(scene.camera, START - 100.0 * Vec3::X);
    scene.frame(0.1);
    assert_near(scene.lead(), -50.0 * Vec3::X, 0.001);
}

#[test]
fn a_new_offset_is_glided_to_and_is_no_movement_of_the_target() {
    let mut scene = Scene::new(|follow| {
        follow.half_life = 0.1;
        follow.look_ahead = ahead(1.0, 1000.0, 0.0);
    });
    scene.follow().offset = 100.0 * Vec3::X;
    scene.frame(0.1);
    assert_near(scene.lead(), 50.0 * Vec3::X, 0.001);
}

#[test]
fn a_target_that_is_gone_leaves_the_camera_where_it_is() {
    let mut scene = Scene::new(|follow| follow.half_life = 0.1);
    scene.insert(CameraPixelSnap(1.0));
    scene.walk(vec3(80.3, 0.0, 0.0));
    scene.frame(FRAME);
    let left = scene.camera();
    assert_ne!(left, START);

    scene.app.world_mut().despawn(scene.target);
    scene.frames(10);
    assert_eq!(scene.camera(), left);

    // Whoever comes next is a new target, and not one that ran here from where the last one was.
    let at = Transform::from_translation(left);
    scene.target = scene.app.world_mut().spawn(at).id();
    let target = scene.target;
    let mut follow = scene.follow();
    follow.target = target;
    follow.look_ahead = ahead(1.0, 1000.0, 0.0);
    scene.frames(2);
    assert_eq!(scene.camera(), left);
}

#[test]
fn a_follow_that_comes_back_glides_there_and_has_forgotten_the_time_before() {
    let mut scene = Scene::new(|follow| {
        follow.half_life = 0.1;
        follow.look_ahead = ahead(1.0, 1000.0, 0.0);
    });
    let mut follow = scene.follow().clone();
    follow.snap = false;
    let camera = scene.camera;
    let mut entity = scene.app.world_mut().entity_mut(camera);
    entity.remove::<CameraFollow>();
    scene.walk(100.0 * Vec3::X);
    scene.frames(10);
    assert_eq!(scene.camera(), START);

    scene.insert(follow);
    scene.frame(0.1);
    assert_near(scene.camera(), START + 50.0 * Vec3::X, 0.001);
}

#[test]
fn a_target_or_a_camera_with_a_parent_is_followed_where_it_is_in_the_world() {
    let mut scene = Scene::new(|_| {});
    let boat = Transform::from_xyz(50.0, 0.0, 0.0).with_scale(Vec3::splat(2.0));
    let boat = scene.app.world_mut().spawn(boat).id();
    let rig = Transform::from_xyz(-7.0, 3.0, 0.0).with_scale(Vec3::splat(0.5));
    let rig = scene.app.world_mut().spawn(rig).id();
    let (target, camera) = (scene.target, scene.camera);
    let mut world = scene.app.world_mut().commands();
    world.entity(target).insert(ChildOf(boat));
    world.entity(camera).insert(ChildOf(rig));

    for x in [100.0, 130.0, 90.0] {
        scene.place(boat, vec3(x, 0.0, 0.0));
        scene.frame(FRAME);
        // In the same frame, and not one later.
        for entity in [target, camera] {
            let drawn = scene.app.world().get::<GlobalTransform>(entity).unwrap();
            assert_near(drawn.translation(), vec3(x + 1000.0, 600.0, 0.0), 0.001);
        }
    }
}

#[test]
fn it_never_turns_the_camera() {
    let mut scene = Scene::new(|follow| follow.offset = vec3(0.0, 8.0, 6.0));
    let turned = Transform::from_xyz(0.0, 0.0, 0.0).looking_to(vec3(0.0, -1.0, -1.0), Vec3::Y);
    scene.insert(turned);
    let target = scene.target;
    let mut entity = scene.app.world_mut().entity_mut(target);
    let mut transform = entity.get_mut::<Transform>().unwrap();
    transform.rotate_y(1.0);
    transform.translation = vec3(10.0, 0.0, -4.0);
    scene.frame(FRAME);

    let camera = scene.app.world().get::<Transform>(scene.camera).unwrap();
    assert_eq!(camera.translation, vec3(10.0, 8.0, 2.0));
    assert_eq!(camera.rotation, turned.rotation);
}

#[test]
fn a_2d_camera_keeps_its_z() {
    let mut scene = Scene::new(|_| {});
    scene.insert((Camera2d, Transform::from_xyz(0.0, 0.0, 9.0)));
    scene.walk(vec3(20.0, 10.0, 5.0));
    scene.frame(FRAME);
    assert_eq!(scene.camera(), vec3(520.0, 310.0, 9.0));

    scene.follow().snap = true;
    scene.frame(FRAME);
    assert_eq!(scene.camera().z, 9.0);
}

// ---- Looking ahead, and teleports ----

#[test]
fn it_leads_a_moving_target_and_comes_back_when_it_stops() {
    // 120 a second for half a second, and then nothing. Eased, and eased with a limit.
    for (speed, expected) in [
        (
            f32::INFINITY,
            [
                (1, 2.668_51),
                (5, 11.505_78),
                (30, 32.428_35),
                (31, 30.024_59),
                (60, 3.217_3),
            ],
        ),
        (
            60.0,
            [
                (1, 1.0),
                (5, 5.0),
                (30, 28.417_56),
                (31, 27.417_56),
                (60, 4.226_27),
            ],
        ),
    ] {
        let mut scene = Scene::new(|follow| follow.look_ahead = ahead(0.3, speed, 0.15));
        for passed in 1..=60 {
            if passed <= 30 {
                scene.walk(vec3(2.0, 2.0, 0.0));
            }
            scene.frame(FRAME);
            if let Some((_, x)) = expected.iter().find(|(at, _)| *at == passed) {
                assert_near(scene.lead(), vec3(*x, 0.0, 0.0), 0.005);
            }
        }
    }
}

#[test]
fn without_a_half_life_the_lead_changes_at_its_speed_and_then_holds() {
    // A lead of 24 pixels, at a pixel a frame.
    let mut scene = Scene::new(|follow| follow.look_ahead = ahead(0.3, 60.0, 0.0));
    scene.insert(CameraPixelSnap(1.0));
    for frame in 1..=120_u32 {
        if frame <= 60 {
            scene.walk(vec3(80.0 / 60.0, 0.0, 0.0));
        }
        scene.frame(FRAME);
        let expected = match frame {
            ..=24 => frame,
            25..=60 => 24,
            61..=84 => 84 - frame,
            _ => 0,
        };
        assert_near(scene.lead(), vec3(expected as f32, 0.0, 0.0), 0.001);
    }
}

#[test]
fn a_jolt_does_not_throw_the_view() {
    for half_life in [0.0, 0.15] {
        let mut scene = Scene::new(|follow| follow.look_ahead = ahead(0.3, 60.0, half_life));
        scene.walk(200.0 * Vec3::X);
        for _ in 0..10 {
            scene.frame(FRAME);
            assert!((0.0..1.01).contains(&scene.lead().x), "{}", scene.lead());
        }
    }
}

#[test]
fn after_a_teleport_snap_puts_it_on_the_target_and_forgets_the_lead() {
    let mut scene = Scene::new(|follow| {
        follow.half_life = 0.2;
        follow.look_ahead = ahead(0.5, 100.0, 0.0);
    });
    for _ in 0..30 {
        scene.walk(vec3(5.0, 0.0, 0.0));
        scene.frame(FRAME);
    }
    assert_ne!(scene.lead(), Vec3::ZERO);

    scene.walk(vec3(-3000.0, 700.0, 0.0));
    scene.follow().snap = true;
    scene.frames(3);
    assert_eq!(scene.lead(), Vec3::ZERO);
}

#[test]
fn a_paused_game_pauses_the_camera() {
    let mut scene = Scene::new(|follow| {
        follow.half_life = 0.1;
        follow.look_ahead = ahead(1.0, 1000.0, 0.0);
    });
    let mut time = scene.app.world_mut().resource_mut::<Time<Virtual>>();
    time.pause();
    scene.walk(100.0 * Vec3::X);
    scene.frames(10);
    assert_eq!(scene.camera(), START);

    // It glides to where the target was put, which took no time and so had no velocity.
    let mut time = scene.app.world_mut().resource_mut::<Time<Virtual>>();
    time.unpause();
    scene.frame(0.1);
    assert_near(scene.camera(), START + 50.0 * Vec3::X, 0.001);
}

// ---- Bounds ----

#[test]
fn the_whole_view_stays_inside_the_bounds() {
    let mut scene = Scene::new(|_| {});
    scene.insert((Projection::Orthographic(view()), level()));
    for (target, expected) in [
        (vec2(0.0, 0.0), vec2(160.0, 90.0)),
        (vec2(500.0, 300.0), vec2(500.0, 300.0)),
        (vec2(990.0, 9000.0), vec2(840.0, 510.0)),
    ] {
        scene.place(scene.target, target.extend(0.0));
        scene.frame(FRAME);
        assert_eq!(scene.camera().truncate(), expected);
    }
}

#[test]
fn a_view_larger_than_the_bounds_is_in_their_middle() {
    let mut scene = Scene::new(|_| {});
    let narrow = CameraBounds::new_2d(Rect::new(100.0, 0.0, 300.0, 600.0));
    scene.insert((Projection::Orthographic(view()), narrow));
    scene.frame(FRAME);
    assert_eq!(scene.camera(), vec3(200.0, 300.0, 0.0));
}

#[test]
fn the_view_is_what_the_projection_and_the_transform_make_of_it() {
    // Zoomed out, off centre, enlarged by its transform, and lying on its side.
    let mut zoomed = OrthographicProjection {
        scale: 2.0,
        ..view()
    };
    zoomed.update(320.0, 180.0);
    let mut corner = OrthographicProjection {
        viewport_origin: Vec2::ZERO,
        ..view()
    };
    corner.update(320.0, 180.0);
    let plain = Transform::default();
    let on_its_side = Transform::from_rotation(bevy_math::Quat::from_rotation_z(
        std::f32::consts::FRAC_PI_2,
    ));

    for (projection, transform, expected) in [
        (zoomed, plain, vec3(320.0, 180.0, 0.0)),
        (corner, plain, Vec3::ZERO),
        (
            view(),
            plain.with_scale(Vec3::splat(2.0)),
            vec3(320.0, 180.0, 0.0),
        ),
        (view(), on_its_side, vec3(90.0, 160.0, 0.0)),
    ] {
        let mut scene = Scene::new(|_| {});
        scene.insert((Projection::Orthographic(projection), transform, level()));
        scene.place(scene.target, vec3(-900.0, -900.0, 0.0));
        scene.frame(FRAME);
        assert_near(scene.camera(), expected, 0.001);
    }
}

#[test]
fn a_perspective_camera_is_itself_kept_inside() {
    let mut scene = Scene::new(|follow| follow.offset = vec3(0.0, 8.0, 6.0));
    let room = CameraBounds {
        min: vec3(-10.0, 0.0, -10.0),
        max: vec3(10.0, 5.0, 10.0),
    };
    let eye = Projection::Perspective(PerspectiveProjection::default());
    scene.insert((eye, room));
    scene.place(scene.target, vec3(-30.0, 0.0, 1.0));
    scene.frame(FRAME);
    assert_eq!(scene.camera(), vec3(-10.0, 5.0, 7.0));
}

#[test]
fn the_view_leaves_an_edge_as_soon_as_the_target_turns_back() {
    let mut scene = Scene::new(|follow| follow.half_life = 0.1);
    scene.insert((Projection::Orthographic(view()), level()));
    scene.place(scene.target, vec3(1000.0, 300.0, 0.0));
    scene.frames(60);
    assert_eq!(scene.camera().x, 840.0);
    // It comes back at 10 a frame, and passes the middle of the view after 16.
    for passed in 1..=18 {
        scene.walk(vec3(-10.0, 0.0, 0.0));
        scene.frame(FRAME);
        assert_eq!(scene.camera().x < 840.0, passed > 16, "{passed}");
    }
}

#[test]
fn bounds_work_without_a_follow_and_for_a_camera_of_the_game() {
    let mut scene = Scene::new(|_| {});
    let camera = scene.camera;
    scene
        .app
        .world_mut()
        .entity_mut(camera)
        .remove::<CameraFollow>();
    scene.insert((Projection::Orthographic(view()), level()));
    for (put, expected) in [(300.0, 300.0), (20.0, 160.0), (161.0, 161.0)] {
        scene.place(camera, vec3(put, 200.0, 0.0));
        scene.frame(FRAME);
        assert_eq!(scene.camera(), vec3(expected, 200.0, 0.0));
    }
}

// ---- Whole pixels ----

#[test]
fn pixel_snap_rounds_the_distance_to_the_target() {
    // From a target at 3.25, and with pixels of another size.
    for (x, pixel, expected) in [
        (10.4, 1.0, 10.25),
        (10.9, 1.0, 11.25),
        (-10.9, 1.0, -10.75),
        (3.75, 1.0, 4.25),
        (2.75, 1.0, 2.25),
        (10.4, 0.5, 10.25),
        (10.6, 0.5, 10.75),
        (10.4, 0.0, 10.4),
        (10.4, f32::NAN, 10.4),
    ] {
        let mut scene = Scene::new(|follow| follow.offset.x = x - 3.25);
        scene.insert(CameraPixelSnap(pixel));
        scene.place(scene.target, vec3(3.25, 0.0, 0.0));
        scene.follow().snap = true;
        scene.frame(FRAME);
        assert_near(scene.camera(), vec3(expected, 0.0, 0.0), 1e-5);
    }
}

#[test]
fn with_pixel_snap_it_stays_whole_pixels_from_a_walking_target_without_falling_behind() {
    for rate in [60, 144] {
        let change = |follow: &mut CameraFollow| {
            follow.half_life = 0.1;
            follow.look_ahead = ahead(0.3, 1000.0, 0.15);
        };
        let mut snapped = Scene::new(change);
        snapped.insert(CameraPixelSnap(1.0));
        let mut plain = Scene::new(change);

        // Three seconds at a speed that is never whole pixels, and two to come to rest.
        let frame = 1.0 / f64::from(rate);
        for passed in 0..rate * 5 {
            for scene in [&mut snapped, &mut plain] {
                if passed < rate * 3 {
                    scene.walk(vec3(73.7, 21.3, 0.0) * frame as f32);
                }
                scene.frame(frame);
            }
            let lead = snapped.lead();
            assert_near(lead, lead.round(), 0.001);
            assert_near(snapped.camera(), plain.camera(), 0.501);
        }
        assert_near(snapped.lead(), Vec3::ZERO, 0.001);
    }
}

#[test]
fn with_pixel_snap_a_camera_at_rest_does_not_tremble() {
    let mut scene = Scene::new(|follow| follow.dead_zone = vec3(30.0, 20.0, 0.0));
    scene.insert(CameraPixelSnap(1.0));
    // It comes to rest between two pixels.
    scene.walk(vec3(50.4, 0.0, 0.0));
    scene.frame(FRAME);
    let rest = scene.camera();
    assert_ne!(rest, START);
    for _ in 0..60 {
        scene.walk(vec3(-0.37, -0.21, 0.0));
        scene.frame(FRAME);
        assert_eq!(scene.camera(), rest);
    }
}

#[test]
fn with_pixel_snap_the_view_stays_inside_the_bounds() {
    let mut scene = Scene::new(|_| {});
    let projection = Projection::Orthographic(view());
    scene.insert((projection, level(), CameraPixelSnap(1.0)));
    scene.follow().offset = vec3(0.7, 0.7, 0.0);
    scene.place(scene.target, vec3(839.2, 509.2, 0.0));
    scene.frame(FRAME);
    assert_eq!(scene.camera(), vec3(840.0, 510.0, 0.0));
}

// ---- The frame ----

#[test]
fn it_moves_after_the_target_and_the_view_and_before_the_transforms_are_final() {
    #[derive(Resource)]
    struct Target(Entity);

    let mut scene = Scene::with(
        |app| {
            // Added first, so that only the sets put them in this order.
            app.add_systems(
                PostUpdate,
                (
                    (|target: Option<Res<Target>>, mut transforms: Query<&mut Transform>| {
                        if let Some(target) = target {
                            transforms.get_mut(target.0).unwrap().translation.x += 10.0;
                        }
                    })
                    .in_set(AnimationSystems),
                    (|mut views: Query<&mut Projection>| {
                        for mut projection in &mut views {
                            projection.update(320.0, 180.0);
                        }
                    })
                    .in_set(CameraUpdateSystems),
                    (|cameras: Query<(&Transform, &GlobalTransform), With<Camera2d>>| {
                        for (transform, drawn) in &cameras {
                            assert_ne!(transform.translation, drawn.translation());
                        }
                    })
                    .after(CameraRigSystems)
                    .before(TransformSystems::Propagate),
                ),
            );
        },
        |_| {},
    );
    scene.insert((Camera2d, level()));
    scene.app.insert_resource(Target(scene.target));
    scene.place(scene.target, Vec3::ZERO);
    // Bevy only knows the size of the view of a new camera by the time it is first drawn.
    scene.frame(FRAME);
    assert_eq!(scene.camera(), vec3(160.0, 90.0, 0.0));

    scene.place(scene.target, vec3(400.0, 200.0, 0.0));
    scene.frame(FRAME);
    let drawn = scene.app.world().get::<GlobalTransform>(scene.camera);
    assert_eq!(drawn.unwrap().translation(), vec3(410.0, 200.0, 0.0));
}

#[test]
fn a_camera_at_rest_does_not_count_as_changed() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let mut scene = Scene::new(|follow| follow.dead_zone = Vec3::splat(30.0));
    scene.insert((
        Projection::Orthographic(view()),
        level(),
        CameraPixelSnap(1.0),
    ));
    scene.app.init_resource::<Changes>().add_systems(
        Last,
        |changed: Query<
            (),
            (
                With<CameraFollow>,
                Or<(Changed<Transform>, Changed<CameraFollow>)>,
            ),
        >,
         mut changes: ResMut<Changes>| {
            changes.0 += changed.iter().count() as u32;
        },
    );
    scene.frame(FRAME);
    scene.app.insert_resource(Changes(0));

    for _ in 0..10 {
        scene.walk(vec3(1.3, 0.0, 0.0));
        scene.frame(FRAME);
    }
    assert_eq!(scene.app.world().resource::<Changes>().0, 0);
    scene.walk(vec3(50.0, 0.0, 0.0));
    scene.frame(FRAME);
    assert_eq!(scene.app.world().resource::<Changes>().0, 1);
}

#[test]
fn numbers_that_make_no_sense_never_reach_the_camera() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0];
    for number in bad {
        let all = Vec3::splat(number);
        let changes: [&dyn Fn(&mut CameraFollow); 6] = [
            &|follow| follow.offset = all,
            &|follow| follow.half_life = f64::from(number),
            &|follow| follow.dead_zone = all,
            &|follow| follow.look_ahead = ahead(number, 100.0, 0.1),
            &|follow| follow.look_ahead = ahead(0.3, number, 0.1),
            &|follow| follow.look_ahead = ahead(0.3, 100.0, f64::from(number)),
        ];
        for change in changes {
            let mut scene = Scene::new(|follow| follow.half_life = 0.1);
            let good = scene.follow().clone();
            change(&mut scene.follow());
            let nonsense = CameraBounds { min: all, max: all };
            for step in 0..20 {
                if step == 10 {
                    scene.insert((nonsense, CameraPixelSnap(number)));
                }
                scene.walk(vec3(2.0, 0.0, 0.0));
                scene.frame(FRAME);
                assert!(scene.camera().is_finite());
            }
            scene.place(scene.target, all / 0.0);
            scene.frames(2);
            assert!(scene.camera().is_finite());

            // And nothing of it stays behind.
            scene.insert(good);
            scene.insert((level(), CameraPixelSnap(1.0)));
            scene.place(scene.target, START);
            scene.frames(120);
            assert_near(scene.camera(), START, 0.1);
        }
    }
}
