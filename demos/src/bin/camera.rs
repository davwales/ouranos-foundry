//! A pixel-art level that is larger than the view. It draws why the camera moves: the yellow cross
//! has to leave the dead zone, and the view stops at the red edge.

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use demos::{Log, Readout, demo, palette};
use ouranos_camera::{
    CameraBounds, CameraFollow, CameraPixelSnap, CameraRigPlugin, CameraRigSystems, CameraShake,
    LookAhead, ShakeStrength,
};

/// The world is drawn this small, and then enlarged to the window.
const VIEW: UVec2 = UVec2::new(320, 180);
const LEVEL: Rect = Rect {
    min: Vec2::ZERO,
    max: Vec2::new(1600.0, 480.0),
};
const GROUND: f32 = 28.0;
const SIZE: Vec2 = Vec2::new(12.0, 20.0);
const DOORS: [Vec2; 2] = [
    Vec2::new(60.3, GROUND + SIZE.y / 2.0),
    Vec2::new(1500.3, GROUND + SIZE.y / 2.0),
];

const HALF_LIFE: f64 = 0.12;
const DEAD_ZONE: Vec3 = Vec3::new(20.0, 28.0, 0.0);
const LOOK_AHEAD: LookAhead = LookAhead {
    seconds: Vec3::new(0.4, 0.0, 0.0),
    speed: 60.0,
    half_life: 0.0,
};

/// The player. Moves in fixed steps, and is drawn in between them.
#[derive(Component)]
struct Body {
    before: Vec2,
    now: Vec2,
    velocity: Vec2,
    grounded: bool,
}

/// Something to stand on.
#[derive(Component)]
struct Solid(Rect);

#[derive(Resource)]
struct Interpolate(bool);

fn main() {
    demo(
        "Camera",
        "A D  run,  Space  jump\n\
         H  a hit,  B  a big explosion,  S  shake strength\n\
         T  teleport,  G  teleport without telling the camera\n\
         1  dead zone: the camera moves when the cross leaves the box\n\
         2  look-ahead: the cross runs ahead of the player\n\
         3  smoothing\n\
         4  bounds: the view stops at the red edge\n\
         5  pixel snap: with this and the dead zone off, stop: the player wobbles on the ground\n\
         6  interpolation: without it the player judders as you run",
    )
    .add_plugins(CameraRigPlugin)
    .insert_resource(Interpolate(true))
    .add_systems(Startup, setup)
    .add_systems(FixedUpdate, run)
    .add_systems(
        RunFixedMainLoop,
        draw_between_steps.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
    )
    .add_systems(Update, (switch, shake, teleport, read_out).chain())
    .add_systems(PostUpdate, explain.after(CameraRigSystems))
    .run();
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut gizmos: ResMut<GizmoConfigStore>,
) {
    gizmos.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 1.0;

    let player = commands
        .spawn((
            Body {
                before: DOORS[0],
                now: DOORS[0],
                velocity: Vec2::ZERO,
                grounded: false,
            },
            Sprite::from_color(palette::PLAYER, SIZE),
            Transform::from_translation(DOORS[0].extend(1.0)),
            children![
                (
                    Sprite::from_color(palette::BACKGROUND, Vec2::new(2.0, 4.0)),
                    Transform::from_xyz(3.0, 5.0, 0.1),
                ),
                (
                    Sprite::from_color(palette::ACCENT, Vec2::new(12.0, 1.0)),
                    Transform::from_xyz(0.0, -3.5, 0.1),
                )
            ],
        ))
        .id();

    let mut canvas = Image::new_target_texture(VIEW.x, VIEW.y, TextureFormat::Rgba8UnormSrgb, None);
    canvas.sampler = ImageSampler::nearest();
    let canvas = images.add(canvas);
    commands.spawn((
        Camera2d,
        Camera {
            order: -1,
            ..default()
        },
        RenderTarget::from(canvas.clone()),
        Msaa::Off,
        CameraFollow {
            half_life: HALF_LIFE,
            dead_zone: DEAD_ZONE,
            look_ahead: Some(LOOK_AHEAD),
            ..CameraFollow::new(player)
        },
        CameraBounds::new_2d(LEVEL),
        CameraPixelSnap(1.0),
        CameraShake::new(Vec2::new(16.0, 12.0), 0.0),
    ));

    let window = RenderLayers::layer(1);
    commands.spawn((Camera2d, IsDefaultUiCamera, Msaa::Off, window.clone()));
    commands.spawn((
        Sprite {
            image: canvas,
            custom_size: Some(VIEW.as_vec2() * 4.0),
            ..default()
        },
        window,
    ));

    build_level(&mut commands);
}

fn build_level(commands: &mut Commands) {
    // Pillars in the background, so that one can see the view move.
    for column in 0..25 {
        let x = 32.0 + 64.0 * column as f32;
        let height = 120.0 + 60.0 * (column as f32 * 1.7).sin();
        commands.spawn((
            Sprite::from_color(palette::SURFACE.with_alpha(0.35), Vec2::new(24.0, height)),
            Transform::from_xyz(x, GROUND + height / 2.0, -1.0),
        ));
    }

    let mut solids = vec![Rect::new(0.0, 0.0, LEVEL.max.x, GROUND)];
    for (x, y, width) in [
        (180, 40, 64),
        (280, 80, 48),
        (360, 120, 64),
        (460, 160, 48),
        (560, 200, 96),
        (700, 240, 48),
        (790, 280, 64),
        (700, 324, 48),
        (560, 364, 80),
        (700, 114, 80),
        (840, 54, 96),
        (980, 94, 48),
        (1080, 134, 64),
        (1200, 174, 48),
        (1290, 114, 64),
        (1400, 54, 48),
    ] {
        let corner = Vec2::new(x as f32, GROUND + y as f32);
        solids.push(Rect::from_corners(
            corner,
            corner + Vec2::new(width as f32, 8.0),
        ));
    }
    for solid in solids {
        let top = Vec2::new(solid.center().x, solid.max.y - 1.0);
        commands.spawn((
            Solid(solid),
            Sprite::from_color(palette::SURFACE, solid.size()),
            Transform::from_translation(solid.center().extend(0.0)),
        ));
        commands.spawn((
            Sprite::from_color(palette::FRIEND, Vec2::new(solid.width(), 2.0)),
            Transform::from_translation(top.extend(0.1)),
        ));
    }
}

fn run(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    solids: Query<&Solid>,
    mut body: Single<&mut Body>,
) {
    let dt = time.delta_secs();
    let direction = f32::from(i8::from(keys.pressed(KeyCode::KeyD)))
        - f32::from(i8::from(keys.pressed(KeyCode::KeyA)));
    let body = &mut **body;
    body.before = body.now;
    let change = (direction * 107.0 - body.velocity.x).clamp(-870.0 * dt, 870.0 * dt);
    body.velocity.x += change;
    body.velocity.y = (body.velocity.y - 700.0 * dt).max(-400.0);
    if body.grounded && keys.pressed(KeyCode::Space) {
        body.velocity.y = 270.0;
    }

    body.now.x = (body.now.x + body.velocity.x * dt)
        .clamp(LEVEL.min.x + SIZE.x / 2.0, LEVEL.max.x - SIZE.x / 2.0);
    let feet = body.now.y - SIZE.y / 2.0;
    body.now.y += body.velocity.y * dt;
    body.grounded = false;
    // The platforms only stop a fall, so one can jump up through them.
    for Solid(solid) in &solids {
        let above = feet >= solid.max.y - 0.01;
        let through = body.now.y - SIZE.y / 2.0 < solid.max.y;
        let beside = (body.now.x - solid.center().x).abs() > (solid.width() + SIZE.x) / 2.0;
        if above && through && !beside {
            body.now.y = solid.max.y + SIZE.y / 2.0;
            body.velocity.y = 0.0;
            body.grounded = true;
        }
    }
}

/// What `TransformInterpolation` does for a physics body.
fn draw_between_steps(
    time: Res<Time<Fixed>>,
    interpolate: Res<Interpolate>,
    mut body: Single<(&Body, &mut Transform)>,
) {
    let (body, transform) = &mut *body;
    let at = if interpolate.0 {
        body.before.lerp(body.now, time.overstep_fraction())
    } else {
        body.now
    };
    transform.translation = at.extend(transform.translation.z);
    if body.velocity.x != 0.0 {
        transform.scale.x = body.velocity.x.signum();
    }
}

fn switch(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut interpolate: ResMut<Interpolate>,
    camera: Single<(
        Entity,
        &mut CameraFollow,
        Has<CameraBounds>,
        Has<CameraPixelSnap>,
    )>,
) {
    let (camera, mut follow, bounds, pixels) = camera.into_inner();
    let mut camera = commands.entity(camera);
    if keys.just_pressed(KeyCode::Digit1) {
        follow.dead_zone = DEAD_ZONE - follow.dead_zone;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        follow.look_ahead = follow.look_ahead.xor(Some(LOOK_AHEAD));
    }
    if keys.just_pressed(KeyCode::Digit3) {
        follow.half_life = HALF_LIFE - follow.half_life;
    }
    if keys.just_pressed(KeyCode::Digit4) {
        if bounds {
            camera.remove::<CameraBounds>();
        } else {
            camera.insert(CameraBounds::new_2d(LEVEL));
        }
    }
    if keys.just_pressed(KeyCode::Digit5) {
        if pixels {
            camera.remove::<CameraPixelSnap>();
        } else {
            camera.insert(CameraPixelSnap(1.0));
        }
    }
    if keys.just_pressed(KeyCode::Digit6) {
        interpolate.0 = !interpolate.0;
    }
}

fn shake(
    keys: Res<ButtonInput<KeyCode>>,
    mut shake: Single<&mut CameraShake>,
    mut strength: ResMut<ShakeStrength>,
    mut log: ResMut<Log>,
) {
    for (key, trauma, what) in [
        (KeyCode::KeyH, 0.35, "a hit"),
        (KeyCode::KeyB, 0.8, "a big explosion"),
    ] {
        if keys.just_pressed(key) {
            shake.add_trauma(trauma);
            log.add(format!("{what}: +{trauma} trauma"));
        }
    }
    if keys.just_pressed(KeyCode::KeyS) {
        strength.0 = if strength.0 > 0.0 {
            strength.0 - 0.5
        } else {
            1.0
        };
    }
}

fn teleport(
    keys: Res<ButtonInput<KeyCode>>,
    mut body: Single<(&mut Body, &mut Transform)>,
    mut follow: Single<&mut CameraFollow>,
    mut log: ResMut<Log>,
) {
    let snap = keys.just_pressed(KeyCode::KeyT);
    if !snap && !keys.just_pressed(KeyCode::KeyG) {
        return;
    }

    let (body, transform) = &mut *body;
    let door = DOORS[usize::from(body.now.x < LEVEL.center().x)];
    (body.before, body.now) = (door, door);
    transform.translation = door.extend(transform.translation.z);
    follow.snap = snap;
    log.add(if snap {
        "teleported"
    } else {
        "teleported, and the camera has to catch up"
    });
}

/// Draws what the camera looks at, where it is by the end of the frame.
fn explain(
    time: Res<Time>,
    mut gizmos: Gizmos,
    mut lead: Local<Vec3>,
    body: Single<(&Body, &Transform)>,
    camera: Single<(&CameraFollow, &Transform, Has<CameraBounds>)>,
) {
    let (body, at) = *body;
    let (follow, camera, bounds) = *camera;
    if bounds {
        gizmos.rect_2d(LEVEL.center(), LEVEL.size() - 1.0, palette::ENEMY);
    }

    let zone = follow.dead_zone.truncate() * 2.0;
    gizmos.rect_2d(camera.translation.xy(), zone, palette::MUTED);
    // The camera keeps the lead to itself, but without a half-life it is easily worked out.
    let ahead = follow.look_ahead.unwrap_or(LookAhead {
        seconds: Vec3::ZERO,
        speed: f32::INFINITY,
        half_life: 0.0,
    });
    let goal = body.velocity.extend(0.0) * ahead.seconds;
    *lead = lead.move_towards(goal, ahead.speed * time.delta_secs());
    gizmos.cross_2d((at.translation + *lead).xy(), 3.0, palette::ACCENT);
}

fn read_out(
    camera: Single<(
        &CameraFollow,
        &CameraShake,
        Has<CameraBounds>,
        Has<CameraPixelSnap>,
    )>,
    strength: Res<ShakeStrength>,
    interpolate: Res<Interpolate>,
    mut readout: ResMut<Readout>,
) {
    let (follow, shake, bounds, pixels) = *camera;
    let on = |on: bool| if on { "on" } else { "off" };
    readout.0 = format!(
        "1 dead zone {}   2 look-ahead {}   3 smoothing {}\n\
         4 bounds {}   5 pixel snap {}   6 interpolation {}\n\
         trauma {:.2}   shake strength {:.0}%",
        on(follow.dead_zone != Vec3::ZERO),
        on(follow.look_ahead.is_some()),
        on(follow.half_life > 0.0),
        on(bounds),
        on(pixels),
        on(interpolate.0),
        shake.trauma,
        strength.0 * 100.0,
    );
}
