//! Lets `scripts/shoot.sh` play a demo and take a picture of it. Bevy's own way to do this
//! needs its audio, and with that a system package.

use std::time::Duration;

use bevy::diagnostic::FrameCount;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::MouseButtonInput;
use bevy::prelude::*;
use bevy::reflect::enums::{DynamicEnum, DynamicVariant};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;

/// The frame to take the picture on, its path, and then `<frame>:<input>` for each input.
const SCRIPT: &str = "DEMO_SCRIPT";

#[derive(Resource)]
struct Script {
    picture: (u32, String),
    inputs: Vec<(u32, Input)>,
}

#[derive(Clone, Copy)]
enum Input {
    Key(KeyCode, ButtonState),
    Click(MouseButton, ButtonState),
    Point(Vec2),
}

pub(crate) fn follow_script(app: &mut App) {
    let Ok(script) = std::env::var(SCRIPT) else {
        return;
    };
    app.insert_resource(parse(&script))
        // However slow the machine, a frame is a frame.
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            Duration::from_secs(1) / 60,
        ))
        .add_systems(Update, (play, take_picture));
}

/// `KeyD` or `MouseLeft` taps, `+KeyD` holds and `-KeyD` lets go. `@900,360` points the mouse.
fn parse(script: &str) -> Script {
    let mut words = script.split_whitespace();
    let frame = |word: &str| -> u32 { word.parse().expect("a frame is a number") };
    let picture = (
        frame(words.next().expect("the script starts with a frame")),
        words.next().expect("the picture has a path").to_owned(),
    );

    let mut inputs = Vec::new();
    for word in words {
        let (at, input) = word.split_once(':').expect("an input is <frame>:<key>");
        let at = frame(at);
        if let Some(place) = input.strip_prefix('@') {
            let (x, y) = place.split_once(',').expect("a place is @<x>,<y>");
            let number = |word: &str| word.parse().expect("x and y are numbers");
            inputs.push((at, Input::Point(Vec2::new(number(x), number(y)))));
            continue;
        }
        let name = input.trim_start_matches(['+', '-']);
        let change = |state| match name {
            "MouseLeft" => Input::Click(MouseButton::Left, state),
            "MouseRight" => Input::Click(MouseButton::Right, state),
            _ => Input::Key(
                KeyCode::from_reflect(&DynamicEnum::new(name, DynamicVariant::Unit))
                    .unwrap_or_else(|| panic!("no key is called {name}")),
                state,
            ),
        };
        if !input.starts_with('-') {
            inputs.push((at, change(ButtonState::Pressed)));
        }
        if !input.starts_with('+') {
            let released = if input.starts_with('-') { at } else { at + 1 };
            inputs.push((released, change(ButtonState::Released)));
        }
    }
    Script { picture, inputs }
}

fn play(
    script: Res<Script>,
    frame: Res<FrameCount>,
    window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    mut keyboard: MessageWriter<KeyboardInput>,
    mut mouse: MessageWriter<MouseButtonInput>,
) {
    let (window, mut pointed) = window.into_inner();
    for &(at, input) in &script.inputs {
        if at != frame.0 {
            continue;
        }
        match input {
            Input::Key(key_code, state) => {
                keyboard.write(KeyboardInput {
                    key_code,
                    logical_key: Key::Unidentified(NativeKey::Unidentified),
                    state,
                    text: None,
                    repeat: false,
                    window,
                });
            }
            Input::Click(button, state) => {
                mouse.write(MouseButtonInput {
                    button,
                    state,
                    window,
                });
            }
            Input::Point(place) => pointed.set_cursor_position(Some(place)),
        }
    }
}

fn take_picture(script: Res<Script>, frame: Res<FrameCount>, mut commands: Commands) {
    let (at, path) = &script.picture;
    if *at == frame.0 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()))
            .observe(
                |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                },
            );
    }
}
