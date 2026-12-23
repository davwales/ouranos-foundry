//! What every demo needs: a window that explains itself, and a log of what happened.

use std::collections::VecDeque;

use bevy::prelude::*;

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

#[derive(Component)]
struct LogText;

#[derive(Component)]
struct ReadoutText;

fn spawn_overlay(mut commands: Commands, title: &str, help: &str) {
    let at = |left, right, top, bottom| {
        (
            Node {
                position_type: PositionType::Absolute,
                left,
                right,
                top,
                bottom,
                ..default()
            },
            // Or it can't be read where the scene moves behind it.
            BackgroundColor(palette::BACKGROUND.with_alpha(0.8)),
        )
    };
    let edge = px(24);

    commands.spawn((
        Text::new(title),
        TextFont::from_font_size(28.0),
        TextColor(palette::TEXT),
        at(edge, auto(), px(20), auto()),
    ));
    commands.spawn((
        Text::new(help),
        TextFont::from_font_size(16.0),
        TextColor(palette::MUTED),
        at(edge, auto(), px(62), auto()),
    ));
    commands.spawn((
        ReadoutText,
        Text::default(),
        TextFont::from_font_size(18.0),
        TextColor(palette::TEXT),
        at(edge, auto(), auto(), edge),
    ));
    commands.spawn((
        LogText,
        Text::default(),
        TextFont::from_font_size(16.0),
        TextColor(palette::MUTED),
        TextLayout::justify(Justify::Right),
        at(auto(), edge, auto(), edge),
    ));
}

fn show_overlay(
    log: Res<Log>,
    readout: Res<Readout>,
    mut log_text: Single<&mut Text, (With<LogText>, Without<ReadoutText>)>,
    mut readout_text: Single<&mut Text, With<ReadoutText>>,
) {
    if log.is_changed() {
        log_text.0 = log.0.iter().cloned().collect::<Vec<_>>().join("\n");
    }
    if readout.is_changed() {
        readout_text.0.clone_from(&readout.0);
    }
}

fn close_on_escape(keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}
