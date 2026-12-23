//! Poison that stacks and ticks, haste that restarts, a shield that is used up.

use bevy::prelude::*;
use demos::{Log, Readout, demo, palette};
use ouranos_effects::{EffectDef, EffectDefs, EffectReportKind, EffectsPlugin, Stacking};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    Poison,
    Haste,
    Shield,
}

type Effects = ouranos_effects::Effects<Effect>;
type EffectsMut<'w, 's> = ouranos_effects::EffectsMut<'w, 's, Effect>;
type EffectMessage = ouranos_effects::EffectMessage<Effect>;

impl Effect {
    const ALL: [Self; 3] = [Self::Poison, Self::Haste, Self::Shield];

    fn color(self) -> Color {
        match self {
            Self::Poison => palette::FRIEND,
            Self::Haste => palette::ACCENT,
            Self::Shield => palette::PLAYER,
        }
    }
}

#[derive(Component)]
struct Hero {
    life: f32,
}

/// The icon of one effect: a slot that empties as its time runs out.
#[derive(Component)]
struct Icon(Effect);

#[derive(Component)]
struct IconFill(Effect);

fn main() {
    let defs = EffectDefs::new([
        (
            Effect::Poison,
            EffectDef::timed(6.0)
                .tick_every(1.0)
                .stacking(Stacking::AddStack)
                .max_stacks(5),
        ),
        (Effect::Haste, EffectDef::timed(4.0)),
        (Effect::Shield, EffectDef::lasting().max_stacks(3)),
    ])
    .expect("the effects are defined above");

    demo(
        "Effects",
        "P  poison: stacks up to 5, ticks every second\n\
         H  haste: applying it again restarts its time\n\
         S  shield: 3 stacks that last until they are used\n\
         Space  take a hit: uses up a shield, or hurts\n\
         C  cleanse: ends the poison early",
    )
    .add_plugins(EffectsPlugin::<Effect>::new(defs))
    .add_systems(Startup, setup)
    .add_systems(Update, (keys, react, walk, draw_icons, read_out).chain())
    .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);
    commands.spawn((
        Hero { life: 100.0 },
        Effects::default(),
        Mesh2d(meshes.add(Circle::new(44.0))),
        MeshMaterial2d(materials.add(palette::PLAYER)),
        Transform::default(),
    ));

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(150),
            justify_content: JustifyContent::Center,
            column_gap: px(14),
            ..default()
        })
        .with_children(|bar| {
            for effect in Effect::ALL {
                bar.spawn((
                    Icon(effect),
                    Node {
                        width: px(84),
                        height: px(84),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(palette::SURFACE),
                ))
                .with_children(|icon| {
                    icon.spawn((
                        IconFill(effect),
                        Node {
                            position_type: PositionType::Absolute,
                            width: percent(100),
                            bottom: px(0),
                            ..default()
                        },
                        BackgroundColor(effect.color().with_alpha(0.45)),
                    ));
                    icon.spawn((
                        Text::default(),
                        TextFont::from_font_size(15.0),
                        TextLayout::justify(Justify::Center),
                        TextColor(palette::TEXT),
                    ));
                });
            }
        });
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut effects: EffectsMut,
    mut hero: Single<(Entity, &mut Hero)>,
    mut log: ResMut<Log>,
) {
    let (entity, hero) = &mut *hero;
    if keys.just_pressed(KeyCode::KeyP) {
        effects.apply(*entity, Effect::Poison);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        effects.apply(*entity, Effect::Haste);
    }
    if keys.just_pressed(KeyCode::KeyS) {
        effects.apply(
            *entity,
            ouranos_effects::Apply::new(Effect::Shield).stacks(3),
        );
    }
    if keys.just_pressed(KeyCode::KeyC) {
        effects.remove(*entity, &Effect::Poison);
    }
    if keys.just_pressed(KeyCode::Space) {
        let blocked = effects.change(*entity, |effects, defs| {
            effects.add_stacks(defs, &Effect::Shield, -1)
        });
        if !blocked {
            hero.life -= 15.0;
            log.add("the hit hurts: -15");
        }
    }
}

fn react(
    mut messages: MessageReader<EffectMessage>,
    mut heroes: Query<&mut Hero>,
    mut log: ResMut<Log>,
) {
    for EffectMessage { entity, report } in messages.read() {
        let Ok(mut hero) = heroes.get_mut(*entity) else {
            continue;
        };
        let mut line = format!("{:?} {:?} x{}", report.id, report.kind, report.stacks);
        if (report.id, report.kind) == (Effect::Poison, EffectReportKind::Ticked) {
            let damage = 2.0 * report.stacks as f32;
            hero.life -= damage;
            line += &format!(": -{damage}");
        }
        log.add(line);
        if hero.life <= 0.0 {
            hero.life = 100.0;
            log.add("fainted, and got up again");
        }
    }
}

fn walk(
    time: Res<Time>,
    mut walked: Local<f32>,
    mut hero: Single<(&Effects, &mut Transform), With<Hero>>,
) {
    let (effects, transform) = &mut *hero;
    let speed = if effects.has(&Effect::Haste) {
        3.0
    } else {
        1.0
    };
    *walked += speed * time.delta_secs();
    transform.translation.x = 260.0 * walked.sin();
}

fn draw_icons(
    effects: Single<&Effects>,
    mut icons: Query<(&Icon, &Children, &mut BackgroundColor)>,
    mut fills: Query<(&IconFill, &mut Node)>,
    mut texts: Query<&mut Text>,
) {
    for (fill, mut node) in &mut fills {
        let left = effects
            .get(&fill.0)
            .map(|e| e.fraction_left().unwrap_or(1.0));
        node.height = percent(100.0 * left.unwrap_or(0.0) as f32);
    }
    for (icon, children, mut background) in &mut icons {
        let effect = effects.get(&icon.0);
        background.0 = icon
            .0
            .color()
            .with_alpha(if effect.is_some() { 0.2 } else { 0.06 });
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                text.0 = format!("{:?}", icon.0);
                if let Some(effect) = effect {
                    text.0 += &format!("\nx{}", effect.stacks());
                    if let Some(remaining) = effect.remaining() {
                        text.0 += &format!("\n{remaining:.1}");
                    }
                }
            }
        }
    }
}

fn read_out(hero: Single<&Hero>, mut readout: ResMut<Readout>) {
    readout.0 = format!("Life {:.0}", hero.life);
}
