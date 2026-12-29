//! Walk up to things and use them. The prompt and its bar are this demo's own.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use demos::{Log, demo, palette};
use ouranos_interaction::{
    Interactable, InteractionArea, InteractionKind, InteractionMessage, InteractionPlugin,
    Interactor, InteractorMut, Wants,
};

const REACH: f32 = 110.0;

/// What the prompt says. The crate has no use for it, so it is the game's own component.
#[derive(Component)]
struct Prompt(&'static str);

#[derive(Component)]
enum Thing {
    Door { open: bool },
    Chest,
    Coin,
    Lever,
}

#[derive(Component)]
struct PromptBox;

#[derive(Component)]
struct PromptText;

#[derive(Component)]
struct HoldBar;

fn main() {
    demo(
        "Interaction",
        "W A S D  walk\n\
         E  use what is outlined: hold it for the chest\n\
         Click on something to walk there and use it\n\
         Q  start and end a conversation, in which nothing can be used\n\
         The lever is focused before anything nearer, because its priority is higher",
    )
    .add_plugins(InteractionPlugin::default())
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (click, walk, arrive, press, react, outline, show_prompt).chain(),
    )
    .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);
    commands.spawn((
        Interactor::new_2d(REACH),
        Wants::default(),
        Mesh2d(meshes.add(Circle::new(26.0))),
        MeshMaterial2d(materials.add(palette::PLAYER)),
        Transform::from_xyz(-420.0, -40.0, 1.0),
    ));

    let things = [
        (
            -300.0,
            40.0,
            260.0,
            "Open",
            palette::ENEMY,
            Thing::Door { open: false },
            0,
            0.0,
        ),
        (
            -60.0,
            70.0,
            50.0,
            "Hold to unlock",
            palette::ACCENT,
            Thing::Chest,
            0,
            1.0,
        ),
        (
            130.0,
            26.0,
            26.0,
            "Pick up",
            palette::FRIEND,
            Thing::Coin,
            0,
            0.0,
        ),
        (
            190.0,
            26.0,
            26.0,
            "Pick up",
            palette::FRIEND,
            Thing::Coin,
            0,
            0.0,
        ),
        (
            330.0,
            18.0,
            90.0,
            "Pull",
            palette::MAGIC,
            Thing::Lever,
            1,
            0.0,
        ),
    ];
    for (x, width, height, prompt, color, thing, priority, hold) in things {
        let is_round = matches!(thing, Thing::Coin);
        let size = if is_round {
            Vec2::ZERO
        } else {
            vec2(width, height)
        };
        let mesh = if is_round {
            meshes.add(Circle::new(width / 2.0))
        } else {
            meshes.add(Rectangle::from_size(size))
        };
        commands.spawn((
            thing,
            Prompt(prompt),
            Interactable {
                priority,
                hold,
                radius: if is_round { width / 2.0 } else { 0.0 },
                ..default()
            },
            InteractionArea {
                size: size.extend(0.0),
                ..default()
            },
            Mesh2d(mesh),
            MeshMaterial2d(materials.add(color)),
            Transform::from_xyz(x, -66.0 + height / 2.0, 0.0),
        ));
    }

    commands
        .spawn((
            PromptBox,
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: px(10).all(),
                ..default()
            },
            BackgroundColor(palette::SURFACE),
        ))
        .with_children(|prompt| {
            prompt.spawn((
                PromptText,
                Text::default(),
                TextFont::from_font_size(16.0),
                TextColor(palette::TEXT),
            ));
            prompt.spawn((
                HoldBar,
                Node {
                    height: px(5),
                    ..default()
                },
                BackgroundColor(palette::ACCENT),
            ));
        });
}

/// Wants what the mouse is on, or nothing any more.
fn click(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    things: Query<(Entity, &Transform, &Interactable, &InteractionArea)>,
    mut wants: Single<&mut Wants>,
) {
    let (camera, place) = *camera;
    let Some(Ok(mouse)) = window
        .cursor_position()
        .filter(|_| mouse.just_pressed(MouseButton::Left))
        .map(|at| camera.viewport_to_world_2d(place, at))
    else {
        return;
    };
    let clicked = things.iter().find(|(_, at, interactable, area)| {
        let half = area.size.xy() / 2.0 + interactable.radius;
        interactable.enabled && (mouse - at.translation.xy()).abs().cmple(half).all()
    });
    wants.0 = clicked.map(|(thing, ..)| thing);
}

fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    player: Single<(&mut Transform, &mut Wants)>,
    things: Query<&Transform, Without<Wants>>,
) {
    let (mut player, mut wants) = player.into_inner();
    let key = |key| f32::from(i8::from(keys.pressed(key)));
    let mut way = vec2(
        key(KeyCode::KeyD) - key(KeyCode::KeyA),
        key(KeyCode::KeyW) - key(KeyCode::KeyS),
    );
    if way != Vec2::ZERO {
        wants.0 = None;
    } else if let Some(there) = wants.0.and_then(|thing| things.get(thing).ok()) {
        way = there.translation.xy() - player.translation.xy();
    }
    let step = way.normalize_or_zero() * 260.0 * time.delta_secs();
    let edge = vec2(600.0, 320.0);
    let place = (player.translation.xy() + step).clamp(-edge, edge);
    player.translation = place.extend(player.translation.z);
}

/// Uses what was clicked on as soon as it is in reach.
fn arrive(player: Single<(Entity, &mut Wants)>, mut interact: InteractorMut) {
    let (player, mut wants) = player.into_inner();
    let focused = interact.get(player).and_then(Interactor::focused);
    if focused.is_some() && focused == wants.0 {
        interact.use_now(player);
        wants.0 = None;
    }
}

fn press(
    keys: Res<ButtonInput<KeyCode>>,
    player: Single<Entity, With<Interactor>>,
    mut interact: InteractorMut,
    mut log: ResMut<Log>,
) {
    if keys.just_pressed(KeyCode::KeyE) && !interact.press(*player) {
        log.add("nothing to use, so E is free");
    }
    if keys.just_released(KeyCode::KeyE) {
        interact.release(*player);
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        let talks = interact.get(*player).is_some_and(Interactor::is_enabled);
        interact.set_enabled(*player, !talks);
        log.add(if talks {
            "a conversation"
        } else {
            "it is over"
        });
    }
}

fn react(
    mut commands: Commands,
    mut messages: MessageReader<InteractionMessage>,
    mut things: Query<(
        &mut Thing,
        &mut Prompt,
        &mut Interactable,
        &mut Transform,
        &MeshMaterial2d<ColorMaterial>,
    )>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut log: ResMut<Log>,
) {
    for message in messages.read() {
        let Ok((mut thing, mut prompt, mut interactable, mut transform, material)) =
            things.get_mut(message.interactable)
        else {
            log.add(format!("{:?} what is gone", message.kind));
            continue;
        };
        log.add(format!("{:?} {:?}", message.kind, prompt.0));
        if message.kind != InteractionKind::Used {
            continue;
        }

        match &mut *thing {
            Thing::Door { open } => {
                *open = !*open;
                prompt.0 = if *open { "Close" } else { "Open" };
                transform.scale.x = if *open { 0.2 } else { 1.0 };
            }
            Thing::Chest => {
                interactable.enabled = false;
                if let Some(mut material) = materials.get_mut(&material.0) {
                    material.color = palette::MUTED;
                }
            }
            Thing::Coin => commands.entity(message.interactable).despawn(),
            Thing::Lever => transform.scale.y = -transform.scale.y,
        }
    }
}

fn outline(
    mut gizmos: Gizmos,
    player: Single<(&Interactor, &Transform)>,
    things: Query<(&Transform, &Interactable, &InteractionArea)>,
) {
    let (interactor, at) = *player;
    gizmos.circle_2d(at.translation.xy(), REACH, palette::SURFACE);
    let focused = interactor.focused();
    if let Some((at, thing, area)) = focused.and_then(|thing| things.get(thing).ok()) {
        let size = area.size.xy() + 2.0 * thing.radius + 12.0;
        gizmos.rect_2d(at.translation.xy(), size, palette::TEXT);
    }
}

fn show_prompt(
    player: Single<(&Interactor, &Transform)>,
    prompts: Query<&Prompt>,
    camera: Single<(&Camera, &GlobalTransform)>,
    mut prompt: Single<(&mut Node, &mut Visibility), With<PromptBox>>,
    mut text: Single<&mut Text, With<PromptText>>,
    mut bar: Single<&mut Node, (With<HoldBar>, Without<PromptBox>)>,
) {
    let (node, visibility) = &mut *prompt;
    let (interactor, at) = *player;
    let focused = interactor.focused();
    let Some(says) = focused.and_then(|thing| prompts.get(thing).ok()) else {
        **visibility = Visibility::Hidden;
        return;
    };

    **visibility = Visibility::Visible;
    text.0 = format!("E  {}", says.0);
    bar.width = percent(100.0 * interactor.hold_progress().unwrap_or(0.0));
    let (camera, camera_at) = *camera;
    let above = at.translation + Vec3::Y * (REACH + 60.0);
    if let Ok(screen) = camera.world_to_viewport(camera_at, above) {
        node.left = px(screen.x - 50.0);
        node.top = px(screen.y);
    }
}
