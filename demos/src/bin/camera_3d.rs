//! The same components on a 3D camera: it follows at an offset, and shakes by turning too.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use demos::{Readout, demo, palette};
use ouranos_camera::{CameraBounds, CameraFollow, CameraRigPlugin, CameraShake, LookAhead};

const OFFSET: Vec3 = Vec3::new(0.0, 9.0, 8.0);
const HALF_LIFE: f64 = 0.15;
const LOOK_AHEAD: LookAhead = LookAhead {
    seconds: Vec3::new(0.5, 0.0, 0.5),
    speed: 8.0,
    half_life: 0.15,
};
/// Where the camera itself can be.
const BOUNDS: CameraBounds = CameraBounds {
    min: Vec3::new(-12.0, 0.0, -4.0),
    max: Vec3::new(12.0, 20.0, 18.0),
};

#[derive(Component)]
struct Figure;

fn main() {
    demo(
        "Camera in 3D",
        "W A S D  walk\n\
         Space  a hit,  B  a big explosion\n\
         T  teleport to the middle\n\
         1  look-ahead: shows more of where you go\n\
         2  smoothing\n\
         3  bounds: the camera stops before the edge of the ground",
    )
    .add_plugins(CameraRigPlugin)
    .add_systems(Startup, setup)
    .add_systems(Update, (walk, act, read_out).chain())
    .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let figure = commands
        .spawn((
            Figure,
            Mesh3d(meshes.add(Capsule3d::new(0.4, 1.0))),
            MeshMaterial3d(materials.add(palette::PLAYER)),
            Transform::from_xyz(0.0, 0.9, 0.0),
            children![(
                Mesh3d(meshes.add(Cuboid::new(0.5, 0.2, 0.3))),
                MeshMaterial3d(materials.add(palette::BACKGROUND)),
                Transform::from_xyz(0.0, 0.5, -0.3),
            )],
        ))
        .id();
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(OFFSET).looking_at(Vec3::ZERO, Vec3::Y),
        CameraFollow {
            offset: OFFSET,
            half_life: HALF_LIFE,
            look_ahead: Some(LOOK_AHEAD),
            ..CameraFollow::new(figure)
        },
        BOUNDS,
        CameraShake::new(Vec2::new(0.25, 0.2), 0.03),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 10.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(palette::SURFACE)),
    ));
    // A ring of pillars, then one of blocks, each in its own colour.
    let pillar = meshes.add(Cylinder::new(0.4, 3.0));
    let block = meshes.add(Cuboid::new(1.6, 1.2, 1.6));
    let colors = [
        palette::FRIEND,
        palette::ENEMY,
        palette::ACCENT,
        palette::MAGIC,
    ];
    for landmark in 0..20_usize {
        let color = colors[landmark % colors.len()];
        let angle = landmark as f32 * TAU / 10.0 + if landmark < 10 { 0.0 } else { PI / 10.0 };
        let (mesh, distance, height) = if landmark < 10 {
            (pillar.clone(), 7.0, 1.5)
        } else {
            (block.clone(), 14.0, 0.6)
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(color)),
            Transform::from_xyz(distance * angle.cos(), height, distance * angle.sin()),
        ));
    }
}

fn walk(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut velocity: Local<Vec3>,
    mut figure: Single<&mut Transform, With<Figure>>,
) {
    let axis = |more, less| f32::from(i8::from(keys.pressed(more)) - i8::from(keys.pressed(less)));
    let wanted = 7.0
        * Vec3::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            0.0,
            axis(KeyCode::KeyS, KeyCode::KeyW),
        )
        .normalize_or_zero();
    *velocity = velocity.move_towards(wanted, 50.0 * time.delta_secs());
    let limit = Vec3::new(19.0, 9.0, 19.0);
    figure.translation = (figure.translation + *velocity * time.delta_secs()).clamp(-limit, limit);
    if wanted != Vec3::ZERO {
        figure.look_to(wanted, Vec3::Y);
    }
}

fn act(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut figure: Single<&mut Transform, With<Figure>>,
    camera: Single<(
        Entity,
        &mut CameraFollow,
        &mut CameraShake,
        Has<CameraBounds>,
    )>,
) {
    let (camera, mut follow, mut shake, bounds) = camera.into_inner();
    if keys.just_pressed(KeyCode::Space) {
        shake.add_trauma(0.35);
    }
    if keys.just_pressed(KeyCode::KeyB) {
        shake.add_trauma(0.8);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        figure.translation = Vec3::Y * figure.translation;
        follow.snap = true;
    }
    if keys.just_pressed(KeyCode::Digit1) {
        follow.look_ahead = follow.look_ahead.xor(Some(LOOK_AHEAD));
    }
    if keys.just_pressed(KeyCode::Digit2) {
        follow.half_life = HALF_LIFE - follow.half_life;
    }
    if keys.just_pressed(KeyCode::Digit3) {
        if bounds {
            commands.entity(camera).remove::<CameraBounds>();
        } else {
            commands.entity(camera).insert(BOUNDS);
        }
    }
}

fn read_out(
    camera: Single<(&CameraFollow, &CameraShake, Has<CameraBounds>)>,
    mut readout: ResMut<Readout>,
) {
    let (follow, shake, bounds) = *camera;
    let on = |on: bool| if on { "on" } else { "off" };
    readout.0 = format!(
        "1 look-ahead {}   2 smoothing {}   3 bounds {}\ntrauma {:.2}",
        on(follow.look_ahead.is_some()),
        on(follow.half_life > 0.0),
        on(bounds),
        shake.trauma,
    );
}
