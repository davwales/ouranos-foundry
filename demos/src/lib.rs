//! What every demo needs: a window that explains itself, and a log of what happened.

use std::collections::VecDeque;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

pub mod palette;
mod shoot;

const LOG_LINES: usize = 14;

/// Starts a demo. `help` says what the keys do, one line each. Escape closes it.
pub fn demo(title: &'static str, help: &'static str) -> App {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: format!("Foundry: {title}"),
            resolution: (1280, 720).into(),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(palette::BACKGROUND))
    .init_resource::<Log>()
    .init_resource::<Readout>()
    .add_systems(Startup, move |commands: Commands| {
        spawn_overlay(commands, title, help);
    })
    .add_systems(Update, close_on_escape)
    .add_systems(PostUpdate, show_overlay);
    shoot::follow_script(&mut app);
    app
}

/// Lines at the right edge, the newest at the bottom. For what just happened.
#[derive(Resource, Default)]
pub struct Log(VecDeque<String>);

impl Log {
    pub fn add(&mut self, line: impl Into<String>) {
        self.0.push_back(line.into());
        while self.0.len() > LOG_LINES {
            self.0.pop_front();
        }
    }
}

/// Text at the bottom left. For how things are now; set it every frame.
#[derive(Resource, Default)]
pub struct Readout(pub String);

/// Attacks for a 2D demo that is played with the mouse, or with the keys alone.
#[derive(SystemParam)]
pub struct Attacks<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera: Single<'w, 's, (&'static Camera, &'static GlobalTransform)>,
}

impl Attacks<'_, '_> {
    /// Which way to attack, if this click or this key was just pressed. A click goes from `here` to
    /// the mouse, and a key goes `ahead`.
    pub fn way(&self, click: MouseButton, key: KeyCode, here: Vec3, ahead: Vec2) -> Option<Vec2> {
        if self.mouse.just_pressed(click) {
            Some(self.to_mouse(here).unwrap_or(ahead))
        } else {
            self.keys.just_pressed(key).then_some(ahead)
        }
    }

    fn to_mouse(&self, here: Vec3) -> Option<Vec2> {
        let (camera, place) = *self.camera;
        let there = camera.viewport_to_world_2d(place, self.window.cursor_position()?);
        (there.ok()? - here.xy()).try_normalize()
    }
}

#[derive(Component)]
struct LogText;

#[derive(Component)]
struct ReadoutText;

fn spawn_overlay(mut commands: Commands, title: &str, help: &str) {
    // Dark, or the text can't be read where the scene is bright or moves behind it.
    let panel = |left, right, top, bottom| {
        (
            Node {
                position_type: PositionType::Absolute,
                left,
                right,
                top,
                bottom,
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            },
            BackgroundColor(palette::BACKGROUND.with_alpha(0.85)),
        )
    };
    let edge = px(12);

    commands.spawn((
        panel(edge, auto(), edge, auto()),
        children![
            (
                Text::new(title),
                TextFont::from_font_size(28.0),
                TextColor(palette::TEXT),
            ),
            (
                Text::new(help),
                TextFont::from_font_size(16.0),
                TextColor(palette::MUTED),
            ),
        ],
    ));
    commands.spawn((
        panel(edge, auto(), auto(), edge),
        Visibility::Hidden,
        children![(
            ReadoutText,
            Text::default(),
            TextFont::from_font_size(18.0),
            TextColor(palette::TEXT),
        )],
    ));
    commands.spawn((
        panel(auto(), edge, auto(), edge),
        Visibility::Hidden,
        children![(
            LogText,
            Text::default(),
            TextFont::from_font_size(16.0),
            TextColor(palette::MUTED),
            TextLayout::justify(Justify::Right),
        )],
    ));
}

fn show_overlay(
    log: Res<Log>,
    readout: Res<Readout>,
    mut log_text: Single<(&mut Text, &ChildOf), (With<LogText>, Without<ReadoutText>)>,
    mut readout_text: Single<(&mut Text, &ChildOf), With<ReadoutText>>,
    mut panels: Query<&mut Visibility>,
) {
    let mut show = |(text, panel): (&mut Text, &ChildOf), new: String| {
        if let Ok(mut visibility) = panels.get_mut(panel.parent()) {
            *visibility = if new.is_empty() {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
        text.0 = new;
    };
    if log.is_changed() {
        let (text, panel) = &mut *log_text;
        let lines: Vec<_> = log.0.iter().cloned().collect();
        show((&mut **text, *panel), lines.join("\n"));
    }
    if readout.is_changed() {
        let (text, panel) = &mut *readout_text;
        show((&mut **text, *panel), readout.0.clone());
    }
}

fn close_on_escape(keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}
