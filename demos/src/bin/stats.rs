//! Gear that changes what a character can do, and a sheet that shows how.

use bevy::prelude::*;
use demos::{Log, Readout, demo, palette};
use ouranos_stats::{Change, Modifier, StatDef, StatsPlugin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stat {
    Strength,
    MaxHealth,
    Speed,
}

/// Who gives modifiers. A slot holds one item, so putting another in it replaces what it gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Hand,
    Finger,
    Body,
    Head,
    Feet,
    Ice,
}

type StatDefs = ouranos_stats::StatDefs<Stat>;
type Stats = ouranos_stats::Stats<Stat, Source>;
type StatsMut<'w, 's> = ouranos_stats::StatsMut<'w, 's, Stat, Source>;
type StatMessage = ouranos_stats::StatMessage<Stat>;

struct Item {
    name: &'static str,
    modifiers: Vec<Modifier<Stat>>,
}

/// One slot, and the items its key goes through before the slot is empty again.
#[derive(Component)]
struct Slot {
    key: KeyCode,
    source: Source,
    items: Vec<Item>,
    worn: Option<usize>,
}

#[derive(Component)]
struct Hero {
    life: f32,
    max_life: f32,
}

#[derive(Component)]
struct LifeBar;

#[derive(Component)]
struct ValueText(Stat);

#[derive(Component)]
struct ModifiersText(Stat);

const STATS: [Stat; 3] = [Stat::Strength, Stat::MaxHealth, Stat::Speed];

fn main() {
    let defs = StatDefs::new([
        (Stat::Strength, StatDef::new(10.0)),
        (Stat::MaxHealth, StatDef::new(100.0).min(1.0)),
        (Stat::Speed, StatDef::new(5.0).min(0.0).max(8.0)),
    ])
    .expect("the stats are defined above");

    demo(
        "Stats",
        "1 to 5  change what is in a slot\n\
         L  level up: a higher base\n\
         F  freeze or thaw: an override\n\
         Space  heal\n\
         \n\
         Try 3 twice: both armours give the same\n\
         health, so the swap reports only speed.\n\
         Try 4 twice: max health goes from 50 to\n\
         150 in one step.\n\
         Try 5 without armour: speed stops at 8.",
    )
    .add_plugins(StatsPlugin::new(defs))
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (
            keys,
            follow_max_health,
            walk,
            write_log,
            draw_sheet,
            draw_slots,
            read_out,
        )
            .chain(),
    )
    .run();
}

fn slots() -> [Slot; 5] {
    use Stat::{MaxHealth, Speed, Strength};

    let slot = |key, source, items| Slot {
        key,
        source,
        items,
        worn: None,
    };
    let item = |name, modifiers| Item { name, modifiers };
    [
        slot(
            KeyCode::Digit1,
            Source::Hand,
            vec![item("Sword", vec![Modifier::add(Strength, 5.0)])],
        ),
        slot(
            KeyCode::Digit2,
            Source::Finger,
            vec![item("Ring", vec![Modifier::percent(Strength, 0.2)])],
        ),
        slot(
            KeyCode::Digit3,
            Source::Body,
            vec![
                item(
                    "Plate armour",
                    vec![
                        Modifier::add(MaxHealth, 50.0),
                        Modifier::percent(Speed, -0.4),
                    ],
                ),
                item("Fine armour", vec![Modifier::add(MaxHealth, 50.0)]),
            ],
        ),
        slot(
            KeyCode::Digit4,
            Source::Head,
            vec![
                item("Cursed helmet", vec![Modifier::add(MaxHealth, -50.0)]),
                item("Blessed helmet", vec![Modifier::add(MaxHealth, 50.0)]),
            ],
        ),
        slot(
            KeyCode::Digit5,
            Source::Feet,
            vec![item("Fast boots", vec![Modifier::multiply(Speed, 2.0)])],
        ),
    ]
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);
    commands.spawn((
        Hero {
            life: 100.0,
            max_life: 100.0,
        },
        Stats::default(),
        Mesh2d(meshes.add(Circle::new(36.0))),
        MeshMaterial2d(materials.add(palette::PLAYER)),
        Transform::from_xyz(0.0, -90.0, 0.0),
        children![
            (
                Sprite::from_color(palette::SURFACE, Vec2::new(1.0, 10.0)),
                Transform::from_xyz(0.0, 60.0, 0.0),
            ),
            (
                LifeBar,
                Sprite::from_color(palette::FRIEND, Vec2::new(1.0, 10.0)),
                Transform::from_xyz(0.0, 60.0, 1.0),
            ),
        ],
    ));

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            right: px(24),
            top: px(24),
            width: px(800),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        })
        .with_children(|sheet| {
            for stat in STATS {
                sheet.spawn((
                    Node {
                        height: px(72),
                        padding: UiRect::axes(px(20), px(0)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(palette::SURFACE),
                    children![
                        text(format!("{stat:?}"), 20.0, palette::TEXT, px(140)),
                        (
                            ModifiersText(stat),
                            text(String::new(), 15.0, palette::MUTED, px(520)),
                        ),
                        (
                            ValueText(stat),
                            text(String::new(), 30.0, palette::ACCENT, px(100)),
                        ),
                    ],
                ));
            }
        });

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(40),
            justify_content: JustifyContent::Center,
            column_gap: px(12),
            ..default()
        })
        .with_children(|bar| {
            for slot in slots() {
                bar.spawn((
                    slot,
                    Node {
                        width: px(124),
                        height: px(84),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(palette::SURFACE),
                    children![(
                        Text::default(),
                        TextFont::from_font_size(14.0),
                        TextLayout::justify(Justify::Center),
                        TextColor(palette::TEXT),
                    )],
                ));
            }
        });
}

fn text(text: String, size: f32, color: Color, width: Val) -> impl Bundle {
    (
        Text::new(text),
        TextFont::from_font_size(size),
        TextColor(color),
        Node { width, ..default() },
    )
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut stats: StatsMut,
    mut hero: Single<(Entity, &mut Hero)>,
    mut slots: Query<&mut Slot>,
    mut frozen: Local<bool>,
) {
    let (entity, hero) = &mut *hero;
    for mut slot in &mut slots {
        if keys.just_pressed(slot.key) {
            let next = slot.worn.map_or(0, |worn| worn + 1);
            slot.worn = (next < slot.items.len()).then_some(next);
            let modifiers = slot.worn.map(|worn| slot.items[worn].modifiers.clone());
            stats.set_modifiers(*entity, slot.source, modifiers.unwrap_or_default());
        }
    }
    if keys.just_pressed(KeyCode::KeyL) {
        stats.change(*entity, |stats, defs| {
            for (stat, more) in [(Stat::Strength, 1.0), (Stat::MaxHealth, 10.0)] {
                let base = stats.base(defs, &stat);
                stats.set_base(stat, base + more);
            }
        });
    }
    if keys.just_pressed(KeyCode::KeyF) {
        *frozen = !*frozen;
        let ice = frozen.then_some(Modifier::override_to(Stat::Speed, 0.0, 0));
        stats.set_modifiers(*entity, Source::Ice, ice);
    }
    if keys.just_pressed(KeyCode::Space) {
        hero.life = hero.max_life;
    }
}

/// Once after all changes, so a swap can't cost the hero any life on the way.
fn follow_max_health(defs: Res<StatDefs>, mut changed: Query<(&Stats, &mut Hero), Changed<Stats>>) {
    for (stats, mut hero) in &mut changed {
        hero.max_life = stats.value(&defs, &Stat::MaxHealth);
        hero.life = hero.life.min(hero.max_life);
    }
}

fn walk(
    time: Res<Time>,
    defs: Res<StatDefs>,
    mut walked: Local<f32>,
    mut hero: Single<(&Stats, &mut Transform), With<Hero>>,
) {
    let (stats, transform) = &mut *hero;
    *walked += 0.3 * stats.value(&defs, &Stat::Speed) * time.delta_secs();
    transform.translation.x = 260.0 * walked.sin();
}

fn write_log(mut messages: MessageReader<StatMessage>, mut log: ResMut<Log>) {
    for StatMessage { report, .. } in messages.read() {
        let (before, after) = (short(report.before), short(report.after));
        log.add(format!("{:?} {before} -> {after}", report.id));
    }
}

fn draw_sheet(
    defs: Res<StatDefs>,
    changed: Query<&Stats, Changed<Stats>>,
    mut values: Query<(&ValueText, &mut Text)>,
    mut lists: Query<(&ModifiersText, &mut Text), Without<ValueText>>,
) {
    for stats in &changed {
        for (value, mut text) in &mut values {
            text.0 = short(stats.value(&defs, &value.0));
        }
        for (list, mut text) in &mut lists {
            text.0 = format!("{} base", short(stats.base(&defs, &list.0)));
            for (source, change) in stats.modifiers(&list.0) {
                let change = match change {
                    Change::Add(amount) => format!("{amount:+}"),
                    Change::Percent(part) => format!("{:+}%", (part * 100.0).round()),
                    Change::Multiply(factor) => format!("x{factor}"),
                    Change::Override { value, .. } => format!("= {value}"),
                };
                text.0 += &format!("   {change} {source:?}");
            }
        }
    }
}

fn draw_slots(
    mut slots: Query<(&Slot, &Children, &mut BackgroundColor), Changed<Slot>>,
    mut texts: Query<&mut Text>,
) {
    for (slot, children, mut background) in &mut slots {
        let worn = slot.worn.map(|worn| &slot.items[worn]);
        background.0 = match worn {
            Some(_) => palette::PLAYER.with_alpha(0.35),
            None => palette::SURFACE,
        };
        let name = worn.map_or("-", |item| item.name);
        let key = format!("{:?}", slot.key).replace("Digit", "");
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                text.0 = format!("{key}  {:?}\n{name}", slot.source);
            }
        }
    }
}

fn read_out(
    hero: Single<(&Hero, &Children)>,
    mut bars: Query<(&mut Sprite, &mut Transform, Has<LifeBar>)>,
    mut readout: ResMut<Readout>,
) {
    let (hero, children) = *hero;
    readout.0 = format!("Life {} of {}", short(hero.life), short(hero.max_life));
    for child in children {
        if let Ok((mut sprite, mut transform, is_life)) = bars.get_mut(*child) {
            let width = if is_life { hero.life } else { hero.max_life };
            sprite.custom_size = Some(Vec2::new(width, 10.0));
            transform.translation.x = (width - hero.max_life) / 2.0;
        }
    }
}

/// At most one digit after the point.
fn short(number: f32) -> String {
    format!("{}", (number * 10.0).round() / 10.0)
}
