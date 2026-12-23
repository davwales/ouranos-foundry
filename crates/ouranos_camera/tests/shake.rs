//! Shaking a camera: how much, for how long, and that nothing of it stays behind.
#![allow(clippy::unwrap_used)]

use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use bevy_app::prelude::*;
use bevy_camera::Camera2d;
use bevy_ecs::prelude::*;
use bevy_math::{EulerRot, Quat, Vec3, vec2, vec3};
use bevy_time::{Time, TimePlugin, TimeUpdateStrategy, Virtual};
use bevy_transform::prelude::*;
use ouranos_camera::{
    CameraFollow, CameraPixelSnap, CameraRigPlugin, CameraRigSystems, CameraShake, ShakeStrength,
};

const FRAME: f64 = 1.0 / 60.0;

struct Scene {
    app: App,
    camera: Entity,
}

impl Scene {
    fn new() -> Self {
        Self::with(shake())
    }

    /// A camera that stands somewhere, and looks down and to the side.
    fn with(shake: CameraShake) -> Self {
        let mut app = App::new();
        app.add_plugins((TimePlugin, TransformPlugin, CameraRigPlugin));
        // The first frame of a game takes no time.
        app.update();
        let camera = app.world_mut().spawn((shake, still())).id();
        Self { app, camera }
    }

    fn frame(&mut self, seconds: f64) {
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                seconds,
            )));
        self.app.update();
    }

    fn add_trauma(&mut self, amount: f32) {
        let mut camera = self.app.world_mut().entity_mut(self.camera);
        camera.get_mut::<CameraShake>().unwrap().add_trauma(amount);
    }

    fn trauma(&self) -> f32 {
        let shake = self.app.world().get::<CameraShake>(self.camera);
        shake.unwrap().trauma
    }

    fn camera(&self) -> Transform {
        *self.app.world().get(self.camera).unwrap()
    }

    /// Where the camera is after each frame, seen from where it would be without the shake.
    fn film(&mut self, frames: u32) -> Vec<Transform> {
        (0..frames)
            .map(|_| {
                self.frame(FRAME);
                shaken_by(self.camera())
            })
            .collect()
    }
}

fn shake() -> CameraShake {
    CameraShake::new(vec2(16.0, 12.0), 0.05)
}

/// One that never stops.
fn lasting() -> CameraShake {
    CameraShake {
        trauma: 1.0,
        decay: 0.0,
        ..shake()
    }
}

fn still() -> Transform {
    Transform::from_xyz(500.3, -20.7, 80.1).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        1.0,
        -0.4,
        0.0,
    ))
}

fn shaken_by(camera: Transform) -> Transform {
    let back = still().rotation.inverse();
    Transform {
        translation: back * (camera.translation - still().translation),
        rotation: back * camera.rotation,
        scale: camera.scale,
    }
}

fn assert_near(found: Vec3, expected: Vec3, within: f32) {
    assert!(
        (found - expected).abs().max_element() <= within,
        "{found} is not {expected}"
    );
}

#[test]
fn trauma_adds_up_to_1_and_runs_out() {
    let mut scene = Scene::with(CameraShake {
        decay: 1.5,
        ..shake()
    });
    scene.add_trauma(0.4);
    assert_eq!(scene.trauma(), 0.4);
    scene.add_trauma(0.9);
    assert_eq!(scene.trauma(), 1.0);

    for passed in 1..=60 {
        scene.frame(FRAME);
        let expected = [(1, 0.975), (10, 0.75), (30, 0.25), (60, 0.0)];
        if let Some((_, trauma)) = expected.iter().find(|(at, _)| *at == passed) {
            assert!((scene.trauma() - trauma).abs() < 1e-5);
        }
    }

    scene.add_trauma(0.5);
    scene.add_trauma(-0.2);
    assert!((scene.trauma() - 0.3).abs() < 1e-6);
    scene.add_trauma(-9.0);
    assert_eq!(scene.trauma(), 0.0);
}

#[test]
fn it_shakes_by_the_square_of_the_trauma() {
    let full = Scene::with(lasting()).film(60);
    for (trauma, amount) in [(0.8, 0.64), (0.5, 0.25), (0.3, 0.09)] {
        let less = Scene::with(CameraShake {
            trauma,
            ..lasting()
        })
        .film(60);
        for (full, less) in full.iter().zip(less) {
            assert_near(less.translation, full.translation * amount, 1e-3);
        }
    }
}

#[test]
fn it_moves_the_camera_in_its_own_space_and_no_further_than_its_limits() {
    let frames = Scene::with(lasting()).film(600);
    let (mut furthest, mut most) = (Vec3::ZERO, Vec3::ZERO);
    for frame in frames {
        furthest = furthest.max(frame.translation.abs());
        let (pitch, yaw, roll) = frame.rotation.to_euler(EulerRot::XYZ);
        most = most.max(vec3(pitch, yaw, roll).abs());
    }
    // It uses most of what it is given, and never moves towards what it looks at.
    assert!(furthest.cmple(vec3(16.001, 12.001, 0.001)).all());
    assert!(furthest.cmpge(vec3(12.0, 9.0, 0.0)).all());
    assert!(most.cmple(Vec3::splat(0.0501)).all());
    assert!(most.cmpge(Vec3::splat(0.0375)).all());
}

#[test]
fn a_2d_camera_only_rolls() {
    let mut scene = Scene::with(lasting());
    let camera = scene.camera;
    let at = Transform::from_xyz(1.0, 2.0, 3.0);
    scene
        .app
        .world_mut()
        .entity_mut(camera)
        .insert((Camera2d, at));
    let mut most: f32 = 0.0;
    for _ in 0..60 {
        scene.frame(FRAME);
        let (pitch, yaw, roll) = scene.camera().rotation.to_euler(EulerRot::XYZ);
        assert_eq!((pitch, yaw), (0.0, 0.0));
        assert_eq!(scene.camera().translation.z, 3.0);
        most = most.max(roll.abs());
    }
    assert!(most > 0.02);
}

#[test]
fn it_is_smooth_and_the_same_at_every_frame_rate() {
    let film = |rate: u32| {
        let mut scene = Scene::with(CameraShake {
            trauma: 1.0,
            ..shake()
        });
        let mut places = vec![Vec3::ZERO];
        for passed in 1..=rate / 2 {
            scene.frame(1.0 / f64::from(rate));
            if passed % (rate / 30) == 0 {
                places.push(shaken_by(scene.camera()).translation);
            }
        }
        places
    };
    let expected = film(30);
    for rate in [60, 150, 240] {
        for (found, expected) in film(rate).into_iter().zip(&expected) {
            assert_near(found, *expected, 0.01);
        }
    }

    // Twenty changes of direction a second at most, so no more than a little in a millisecond.
    let mut scene = Scene::with(lasting());
    scene.frame(0.001);
    let mut last = shaken_by(scene.camera()).translation;
    for _ in 0..1000 {
        scene.frame(0.001);
        let now = shaken_by(scene.camera()).translation;
        assert_near(now, last, 1.0);
        last = now;
    }
}

#[test]
fn the_same_seed_gives_the_same_shake() {
    let film = |seed| Scene::with(CameraShake { seed, ..lasting() }).film(30);
    assert_eq!(film(7), film(7));
    assert_ne!(film(7), film(8));

    // But the second hit isn't the first one again.
    let mut scene = Scene::with(CameraShake {
        decay: 4.0,
        ..shake()
    });
    scene.add_trauma(1.0);
    let first = scene.film(30);
    scene.add_trauma(1.0);
    assert_ne!(first, scene.film(30));
}

#[test]
fn nothing_of_it_stays_behind() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let mut scene = Scene::new();
    scene.app.init_resource::<Changes>().add_systems(
        Last,
        |changed: Query<(), Or<(Changed<Transform>, Changed<CameraShake>)>>,
         mut changes: ResMut<Changes>| {
            changes.0 += changed.iter().count() as u32;
        },
    );
    for _ in 0..20 {
        scene.add_trauma(0.7);
        assert_ne!(scene.film(20)[10], Transform::IDENTITY);
    }
    scene.film(60);
    assert_eq!(scene.trauma(), 0.0);
    assert_eq!(scene.camera(), still());

    scene.app.insert_resource(Changes(0));
    scene.film(10);
    assert_eq!(scene.app.world().resource::<Changes>().0, 0);
}

#[test]
fn a_shake_that_is_removed_is_taken_away_to_the_last_digit() {
    let mut scene = Scene::with(lasting());
    // Long enough for rounding to add up.
    scene.film(1000);
    assert_ne!(scene.camera(), still());
    let camera = scene.camera;
    scene
        .app
        .world_mut()
        .entity_mut(camera)
        .remove::<CameraShake>();
    scene.frame(FRAME);
    assert_eq!(scene.camera(), still());
}

#[test]
fn the_game_never_sees_the_shake_in_the_transform_but_it_is_drawn() {
    let mut scene = Scene::with(lasting());
    scene.frame(FRAME);
    scene.app.add_systems(
        Update,
        |camera: Single<(&Transform, &GlobalTransform), With<CameraShake>>| {
            let (transform, drawn) = *camera;
            assert_eq!(*transform, still());
            assert_ne!(drawn.compute_transform(), still());
        },
    );
    scene.film(30);
}

#[test]
fn what_the_game_does_with_the_camera_meanwhile_stays() {
    #[derive(Resource)]
    struct Look(f32);

    let mut scene = Scene::new();
    scene.app.insert_resource(Look(0.0)).add_systems(
        Update,
        |mut look: ResMut<Look>, mut camera: Single<&mut Transform, With<CameraShake>>| {
            // Assigned outright, as a mouse look does it.
            look.0 += 0.01;
            camera.rotation = Quat::from_rotation_y(look.0);
            camera.translation.x += 1.0;
        },
    );
    // And one that moves it after the shake.
    scene.app.add_systems(
        PostUpdate,
        (|mut camera: Single<&mut Transform, With<CameraShake>>| {
            camera.translation.y += 1.0;
        })
        .after(CameraRigSystems),
    );
    scene.add_trauma(0.9);
    scene.film(60);

    assert_eq!(scene.trauma(), 0.0);
    assert_near(
        scene.camera().translation,
        still().translation + vec3(60.0, 60.0, 0.0),
        0.001,
    );
    let turned = scene.camera().rotation;
    assert!(turned.angle_between(Quat::from_rotation_y(0.6)) < 0.001);
}

#[test]
fn a_turn_that_is_made_after_the_shake_stays_too() {
    let mut scene = Scene::with(CameraShake {
        trauma: 0.9,
        ..shake()
    });
    scene.film(5);
    let camera = scene.camera;
    let mut transform = scene.app.world_mut().get_mut::<Transform>(camera).unwrap();
    transform.rotate_y(FRAC_PI_2);
    scene.film(60);
    let expected = Quat::from_rotation_y(FRAC_PI_2) * still().rotation;
    assert!(scene.camera().rotation.angle_between(expected) < 0.001);
    assert_near(scene.camera().translation, still().translation, 0.001);
}

#[test]
fn a_follow_does_not_chase_the_shake() {
    let mut scene = Scene::new();
    let target = scene.app.world_mut().spawn(Transform::default()).id();
    let camera = scene.camera;
    let follow = CameraFollow {
        half_life: 0.3,
        ..CameraFollow::new(target)
    };
    scene
        .app
        .world_mut()
        .entity_mut(camera)
        .insert(follow.clone());
    let calm = scene.app.world_mut().spawn(follow).id();
    scene.frame(FRAME);
    scene.add_trauma(0.9);

    let apart: Vec<_> = (0..60)
        .map(|_| {
            let mut target = scene.app.world_mut().get_mut::<Transform>(target).unwrap();
            target.translation.x += 5.0;
            scene.frame(FRAME);
            let calm = scene.app.world().get::<Transform>(calm).unwrap();
            scene.camera().translation.distance(calm.translation)
        })
        .collect();
    assert!(apart[5] > 1.0);
    assert_eq!(scene.trauma(), 0.0);
    assert_eq!(apart[59], 0.0);
}

#[test]
fn the_strength_goes_for_every_camera_also_one_that_comes_later() {
    let film = |strength: f32| {
        let mut app = App::new();
        // Before the plugin, as a game that has just read its settings.
        app.insert_resource(ShakeStrength(strength)).add_plugins((
            TimePlugin,
            TransformPlugin,
            CameraRigPlugin,
        ));
        app.update();
        let camera = app.world_mut().spawn((shake(), still())).id();
        let mut scene = Scene { app, camera };
        scene.add_trauma(1.0);
        let mut trauma = Vec::new();
        let frames: Vec<_> = (0..59)
            .map(|_| {
                scene.frame(FRAME);
                trauma.push(scene.trauma());
                scene.camera()
            })
            .collect();
        (frames, trauma)
    };

    let (full, trauma) = film(1.0);
    let (half, half_trauma) = film(0.5);
    // Half as far, for just as long.
    assert_eq!(trauma, half_trauma);
    for (full, half) in full.iter().zip(&half) {
        let expected = shaken_by(*full).translation / 2.0;
        assert_near(shaken_by(*half).translation, expected, 1e-3);
        let turned = full.rotation.angle_between(still().rotation) / 2.0;
        let half = half.rotation.angle_between(still().rotation);
        assert!((half - turned).abs() < 1e-3);
    }

    for off in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let (frames, off_trauma) = film(off);
        assert_eq!(trauma, off_trauma);
        assert!(frames.iter().all(|camera| *camera == still()));
    }
}

#[test]
fn with_pixel_snap_it_moves_in_whole_pixels() {
    let mut scene = Scene::with(lasting());
    let camera = scene.camera;
    scene
        .app
        .world_mut()
        .entity_mut(camera)
        .insert((CameraPixelSnap(2.0), Transform::IDENTITY));
    let mut moved = false;
    for _ in 0..60 {
        scene.frame(FRAME);
        let pixels = scene.camera().translation / 2.0;
        assert_eq!(pixels, pixels.round());
        moved |= pixels.x.abs() > 2.0;
    }
    assert!(moved);
}

#[test]
fn a_paused_game_pauses_the_shake() {
    let mut scene = Scene::new();
    scene.add_trauma(1.0);
    let shaken = scene.film(10)[9];
    let trauma = scene.trauma();
    scene
        .app
        .world_mut()
        .resource_mut::<Time<Virtual>>()
        .pause();
    assert!(scene.film(10).iter().all(|frame| *frame == shaken));
    assert_eq!(scene.trauma(), trauma);
}

#[test]
fn numbers_that_make_no_sense_leave_the_camera_alone() {
    for number in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let changes: [&dyn Fn(&mut CameraShake); 6] = [
            &|shake| shake.add_trauma(number),
            &|shake| shake.trauma = number,
            &|shake| shake.decay = number,
            &|shake| shake.max_offset.x = number,
            &|shake| shake.max_rotation = number,
            &|shake| shake.frequency = number,
        ];
        for change in changes {
            let mut scene = Scene::with(lasting());
            let camera = scene.camera;
            let mut shake = scene.app.world_mut().get_mut(camera).unwrap();
            change(&mut shake);
            for frame in scene.film(10) {
                assert!(frame.is_finite());
            }
            // And nothing of it stays behind.
            let mut entity = scene.app.world_mut().entity_mut(camera);
            entity.insert(lasting());
            assert_ne!(scene.film(10)[9], shaken_by(still()));
            let mut entity = scene.app.world_mut().entity_mut(camera);
            entity.remove::<CameraShake>();
            scene.frame(FRAME);
            assert_eq!(scene.camera(), still());
        }
    }
}
