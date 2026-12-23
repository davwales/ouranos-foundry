//! Three slots that survive being damaged. Quit and start again: what you saved is still there.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use demos::{Log, Readout, demo, palette};
use ouranos_saves::{SaveData, SaveError};
use serde::{Deserialize, Serialize};

/// Raise it when the shape of the saved data changes.
const VERSION: u32 = 1;
const SLOTS: [&str; 3] = ["slot-1", "slot-2", "slot-3"];
const FLOOR: f32 = 60.0;

/// What the load menu shows of a save.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Summary {
    coins: u32,
    seconds: f64,
}

type SaveSlots = ouranos_saves::SaveSlots<Summary>;

#[derive(Component, Clone, Serialize, Deserialize)]
struct Player {
    x: f32,
    coins: u32,
    seconds: f64,
}

/// A coin on the floor, by an id that means the same after loading.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct CoinId(u32);

type Coins = BTreeMap<CoinId, f32>;

#[derive(Resource)]
struct Folder(PathBuf);

#[derive(Resource, Default)]
struct Chosen(usize);

/// Text of one slot in the load menu.
#[derive(Component)]
struct Card(usize);

/// The files may have changed, so the load menu has to look again.
#[derive(Message)]
struct Look;

fn main() {
    let folder = folder();
    demo(
        "Saves",
        "A D  walk, and pick up coins\n\
         1 2 3  choose a slot\n\
         S  save          B  save in the background\n\
         L  load          N  new game          X  delete the slot\n\
         G  write garbage into its file. Save twice before, and loading gives the backup\n\
         Close the demo and start it again: the slots are still there",
    )
    .insert_resource(SaveSlots::new(&folder, VERSION))
    .insert_resource(Folder(folder))
    .init_resource::<SaveData>()
    .init_resource::<Chosen>()
    .add_message::<Look>()
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (
            walk, pick_up, choose, save, load, new_game, delete, damage, finished, place, menu,
            read_out,
        )
            .chain(),
    )
    .run();
}

/// Pictures start with empty slots, whatever the run before them left behind.
fn folder() -> PathBuf {
    let takes_picture = std::env::var_os("DEMO_SCRIPT").is_some();
    let name = if takes_picture {
        "ouranos-saves-picture"
    } else {
        "ouranos-saves-demo"
    };
    let folder = std::env::temp_dir().join(name);
    if takes_picture {
        let _ = fs::remove_dir_all(&folder);
    }
    folder
}

fn new_coins() -> Coins {
    (0..6)
        .map(|i| (CoinId(i), -300.0 + 120.0 * i as f32))
        .collect()
}

fn setup(mut commands: Commands, mut look: MessageWriter<Look>) {
    commands.spawn(Camera2d);
    commands.spawn((
        Sprite::from_color(palette::SURFACE, Vec2::new(1000.0, 8.0)),
        Transform::from_xyz(0.0, FLOOR - 4.0, 0.0),
    ));
    spawn(
        &mut commands,
        Player {
            x: -420.0,
            coins: 0,
            seconds: 0.0,
        },
        new_coins(),
    );

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: px(400),
            justify_content: JustifyContent::Center,
            column_gap: px(16),
            ..default()
        })
        .with_children(|menu| {
            for slot in 0..SLOTS.len() {
                menu.spawn((
                    Card(slot),
                    Text::default(),
                    TextFont::from_font_size(16.0),
                    TextColor(palette::TEXT),
                    Node {
                        width: px(240),
                        height: px(124),
                        padding: px(14).all(),
                        border: px(3).all(),
                        ..default()
                    },
                    BorderColor::all(palette::SURFACE),
                    BackgroundColor(palette::SURFACE),
                ));
            }
        });
    look.write(Look);
}

fn spawn(commands: &mut Commands, player: Player, coins: Coins) {
    commands.spawn((
        player,
        Sprite::from_color(palette::PLAYER, Vec2::new(36.0, 60.0)),
    ));
    for (id, x) in coins {
        commands.spawn((
            id,
            Sprite::from_color(palette::ACCENT, Vec2::splat(20.0)),
            Transform::from_xyz(x, FLOOR + 10.0, 0.0),
        ));
    }
}

fn walk(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut player: Single<&mut Player>) {
    let direction = f32::from(i8::from(keys.pressed(KeyCode::KeyD)))
        - f32::from(i8::from(keys.pressed(KeyCode::KeyA)));
    player.x = (player.x + direction * 260.0 * time.delta_secs()).clamp(-480.0, 480.0);
    player.seconds += time.delta_secs_f64();
}

fn pick_up(
    mut commands: Commands,
    mut player: Single<&mut Player>,
    coins: Query<(Entity, &Transform), With<CoinId>>,
) {
    for (coin, at) in &coins {
        if (at.translation.x - player.x).abs() < 28.0 {
            player.coins += 1;
            commands.entity(coin).despawn();
        }
    }
}

fn place(mut player: Single<(&Player, &mut Transform)>) {
    let (player, transform) = &mut *player;
    transform.translation = Vec3::new(player.x, FLOOR + 30.0, 1.0);
}

fn choose(keys: Res<ButtonInput<KeyCode>>, mut chosen: ResMut<Chosen>) {
    for (slot, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .into_iter()
        .enumerate()
    {
        if keys.just_pressed(key) {
            chosen.0 = slot;
        }
    }
}

/// Puts what is in the game right now into the data.
fn remember(
    data: &mut SaveData,
    player: &Player,
    coins: &Query<(&CoinId, &Transform)>,
) -> Result<(), SaveError> {
    let coins: Coins = coins
        .iter()
        .map(|(id, at)| (*id, at.translation.x))
        .collect();
    data.set("player", player)?;
    data.set("coins", &coins)
}

fn save(
    keys: Res<ButtonInput<KeyCode>>,
    chosen: Res<Chosen>,
    player: Single<&Player>,
    coins: Query<(&CoinId, &Transform)>,
    mut data: ResMut<SaveData>,
    mut slots: ResMut<SaveSlots>,
    mut look: MessageWriter<Look>,
    mut log: ResMut<Log>,
) {
    let in_background = keys.just_pressed(KeyCode::KeyB);
    if !in_background && !keys.just_pressed(KeyCode::KeyS) {
        return;
    }

    if let Err(problem) = remember(&mut data, *player, &coins) {
        log.add(format!("not saved: {problem}"));
        return;
    }
    let slot = SLOTS[chosen.0];
    let summary = Summary {
        coins: player.coins,
        seconds: player.seconds,
    };
    if in_background {
        slots.save_in_background(slot, &data, &summary);
        log.add(format!("{slot}: saving, and the game goes on"));
        return;
    }
    match slots.save(slot, &data, &summary) {
        Ok(()) => log.add(format!("{slot}: saved")),
        Err(problem) => log.add(format!("not saved: {problem}")),
    }
    look.write(Look);
}

fn finished(slots: Res<SaveSlots>, mut look: MessageWriter<Look>, mut log: ResMut<Log>) {
    for save in slots.finished() {
        match save.result {
            Ok(()) => log.add(format!("{}: saved in the background", save.slot)),
            Err(problem) => log.add(format!("not saved: {problem}")),
        }
        look.write(Look);
    }
}

fn load(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    chosen: Res<Chosen>,
    old: Query<Entity, Or<(With<Player>, With<CoinId>)>>,
    slots: Res<SaveSlots>,
    mut data: ResMut<SaveData>,
    mut log: ResMut<Log>,
) {
    if !keys.just_pressed(KeyCode::KeyL) {
        return;
    }

    let slot = SLOTS[chosen.0];
    let read = || -> Result<_, SaveError> {
        let loaded = slots.load(slot)?;
        let player: Option<Player> = loaded.data.get("player")?;
        let coins: Option<Coins> = loaded.data.get("coins")?;
        Ok((loaded, player, coins))
    };
    match read() {
        Ok((loaded, Some(player), coins)) => {
            old.iter()
                .for_each(|entity| commands.entity(entity).despawn());
            spawn(&mut commands, player, coins.unwrap_or_default());
            *data = loaded.data;
            log.add(if loaded.header.from_backup {
                format!("{slot}: damaged, so this is its backup")
            } else {
                format!("{slot}: loaded")
            });
        }
        Ok((_, None, _)) => log.add(format!("{slot}: nobody is in it")),
        Err(problem) => log.add(format!("not loaded: {problem}")),
    }
}

fn new_game(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    old: Query<Entity, Or<(With<Player>, With<CoinId>)>>,
    mut data: ResMut<SaveData>,
    mut log: ResMut<Log>,
) {
    if keys.just_pressed(KeyCode::KeyN) {
        old.iter()
            .for_each(|entity| commands.entity(entity).despawn());
        spawn(
            &mut commands,
            Player {
                x: -420.0,
                coins: 0,
                seconds: 0.0,
            },
            new_coins(),
        );
        data.clear();
        log.add("a new game");
    }
}

fn delete(
    keys: Res<ButtonInput<KeyCode>>,
    chosen: Res<Chosen>,
    mut slots: ResMut<SaveSlots>,
    mut look: MessageWriter<Look>,
    mut log: ResMut<Log>,
) {
    if keys.just_pressed(KeyCode::KeyX) {
        let slot = SLOTS[chosen.0];
        log.add(match slots.delete(slot) {
            Ok(true) => format!("{slot}: deleted, with its backup"),
            Ok(false) => format!("{slot}: was empty already"),
            Err(problem) => format!("not deleted: {problem}"),
        });
        look.write(Look);
    }
}

/// What a failing disk might do. The second time it hits the backup too.
fn damage(
    keys: Res<ButtonInput<KeyCode>>,
    chosen: Res<Chosen>,
    folder: Res<Folder>,
    slots: Res<SaveSlots>,
    mut look: MessageWriter<Look>,
    mut log: ResMut<Log>,
) {
    if !keys.just_pressed(KeyCode::KeyG) {
        return;
    }

    let slot = SLOTS[chosen.0];
    let file = match slots.header(slot) {
        Ok(header) if header.from_backup => format!("{slot}.save.bak"),
        Ok(_) => format!("{slot}.save"),
        Err(problem) => {
            log.add(format!("nothing to damage: {problem}"));
            return;
        }
    };
    match fs::write(folder.0.join(&file), "\0\0\0 garbage \0\0\0") {
        Ok(()) => log.add(format!("{file}: now full of garbage")),
        Err(problem) => log.add(format!("{file}: {problem}")),
    }
    look.write(Look);
}

fn menu(
    mut look: MessageReader<Look>,
    slots: Res<SaveSlots>,
    chosen: Res<Chosen>,
    mut cards: Query<(&Card, &mut Text, &mut TextColor, &mut BorderColor)>,
) {
    let has_changed = look.read().count() > 0;
    for (card, mut text, mut color, mut border) in &mut cards {
        let edge = if card.0 == chosen.0 {
            palette::PLAYER
        } else {
            palette::SURFACE
        };
        *border = BorderColor::all(edge);
        if !has_changed {
            continue;
        }

        let slot = SLOTS[card.0];
        let (says, shade) = match slots.header(slot) {
            Ok(header) => {
                let played = header.metadata.map_or_else(String::new, |summary| {
                    format!("{} coins\nplayed {:.0} s\n", summary.coins, summary.seconds)
                });
                let when = ago(header.saved_at);
                if header.from_backup {
                    (format!("{played}backup from {when}"), palette::ACCENT)
                } else {
                    (format!("{played}saved {when}"), palette::TEXT)
                }
            }
            Err(SaveError::Empty(_)) => ("empty".to_owned(), palette::MUTED),
            Err(SaveError::Damaged { .. }) => (
                "damaged, and without\na good backup".to_owned(),
                palette::ENEMY,
            ),
            Err(problem) => (problem.to_string(), palette::ENEMY),
        };
        text.0 = format!("{slot}\n{says}");
        color.0 = shade;
    }
}

/// The clock may have been changed since, so this can't rely on the past being before now.
fn ago(saved_at: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |now| now.as_secs() as i64);
    match now.saturating_sub(saved_at) / 60 {
        ..1 => "just now".to_owned(),
        minutes @ 1..120 => format!("{minutes} min ago"),
        minutes => format!("{} h ago", minutes / 60),
    }
}

fn read_out(player: Single<&Player>, folder: Res<Folder>, mut readout: ResMut<Readout>) {
    readout.0 = format!(
        "Coins {}\nPlayed {:.0} s\nFiles in {}",
        player.coins,
        player.seconds,
        folder.0.display()
    );
}
