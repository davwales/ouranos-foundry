//! Lets `Automation/shoot.sh` play a demo and take a picture of it. Bevy's own way to do this
//! needs its audio, and with that a system package.

use std::time::Duration;

use bevy::diagnostic::FrameCount;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::prelude::*;
use bevy::reflect::enums::{DynamicEnum, DynamicVariant};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;

/// The frame to take the picture on, its path, and then `<frame>:<key>` for each key.
const SCRIPT: &str = "DEMO_SCRIPT";

#[derive(Resource)]
struct Script {
    picture: (u32, String),
    keys: Vec<(u32, KeyCode, ButtonState)>,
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
        .add_systems(Update, (press_keys, take_picture));
}

/// `KeyD` taps a key, `+KeyD` holds it and `-KeyD` lets go.
fn parse(script: &str) -> Script {
    let mut words = script.split_whitespace();
    let frame = |word: &str| -> u32 { word.parse().expect("a frame is a number") };
    let picture = (
        frame(words.next().expect("the script starts with a frame")),
        words.next().expect("the picture has a path").to_owned(),
    );

    let mut keys = Vec::new();
    for word in words {
        let (at, key) = word.split_once(':').expect("a key is <frame>:<key>");
        let at = frame(at);
        let name = key.trim_start_matches(['+', '-']);
        let code = KeyCode::from_reflect(&DynamicEnum::new(name, DynamicVariant::Unit))
            .unwrap_or_else(|| panic!("no key is called {name}"));
        if !key.starts_with('-') {
            keys.push((at, code, ButtonState::Pressed));
        }
        if !key.starts_with('+') {
            let released = if key.starts_with('-') { at } else { at + 1 };
            keys.push((released, code, ButtonState::Released));
        }
    }
    Script { picture, keys }
}

fn press_keys(
    script: Res<Script>,
    frame: Res<FrameCount>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut keyboard: MessageWriter<KeyboardInput>,
) {
    for &(at, key_code, state) in &script.keys {
        if at == frame.0 {
            keyboard.write(KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window: *window,
            });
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
