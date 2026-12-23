//! Four slots: a bolt with a cooldown, a dash with charges, a charged shot, and a beam that drains.

use bevy::prelude::*;
use demos::{Log, Readout, demo, palette};
use ouranos_abilities::{
    AbilitiesPlugin, AbilitiesSystems, AbilityDef, AbilityDefs, AbilityReportKind, HoldCost,
    HoldDef,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ability {
    Bolt,
    Dash,
    Shot,
    Beam,
}

type Abilities = ouranos_abilities::Abilities<Ability, Slot>;
type AbilitiesMut<'w, 's> = ouranos_abilities::AbilitiesMut<'w, 's, Ability, Slot>;
type AbilityMessage = ouranos_abilities::AbilityMessage<Ability>;

impl Ability {
    const ALL: [Self; 4] = [Self::Bolt, Self::Dash, Self::Shot, Self::Beam];

    fn color(self) -> Color {
        match self {
            Self::Bolt => palette::ACCENT,
            Self::Dash => palette::FRIEND,
            Self::Shot => palette::ENEMY,
            Self::Beam => palette::MAGIC,
        }
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
struct Slot(usize);

impl Slot {
    const ALL: [Self; 4] = [Self(0), Self(1), Self(2), Self(3)];
    const KEYS: [KeyCode; 4] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ];
}

const FULL_MANA: f32 = 100.0;
const MANA_PER_SECOND: f32 = 8.0;
const STUN: f32 = 2.0;
const TARGET_X: f32 = 400.0;

#[derive(Component)]
struct Mana(f32);

impl Mana {
    fn pay(&mut self, cost: f32) -> bool {
        let can_pay = self.0 >= cost;
        if can_pay {
            self.0 -= cost;
        }
        can_pay
    }
}

#[derive(Component)]
struct Caster {
    x: f32,
    stunned_for: f32,
}

#[derive(Component)]
struct Target {
    damage: f32,
    flash: f32,
}

#[derive(Component)]
struct Missile {
    damage: f32,
}

/// What grows at the caster's hand while a shot is held.
#[derive(Component)]
struct Orb;

#[derive(Component)]
struct BeamLine;

#[derive(Component)]
struct ManaBar;

#[derive(Component)]
struct Shade(Slot);

#[derive(Component)]
struct Power(Slot);

#[derive(Resource)]
struct Look {
    circle: Handle<Mesh>,
    bolt: Handle<ColorMaterial>,
    shot: Handle<ColorMaterial>,
}

fn main() {
    let defs = AbilityDefs::new([
        (Ability::Bolt, AbilityDef::new().cooldown(0.8).cost(10.0)),
        (Ability::Dash, AbilityDef::new().cooldown(3.0).charges(2)),
        (
            Ability::Shot,
            AbilityDef::new()
                .cooldown(2.0)
                .cost(40.0)
                .hold(HoldDef::up_to(1.5).at_least(0.2).paid(HoldCost::Scaled)),
        ),
        (
            Ability::Beam,
            AbilityDef::new()
                .cooldown(1.5)
                .cost(35.0)
                .hold(HoldDef::endless().paid(HoldCost::Drained)),
        ),
    ])
    .expect("the abilities are defined above");

    demo(
        "Abilities",
        "1 to 4  use what is in the slot; hold the key for the shot and the beam\n\
         Bolt waits after each use. Dash stores 2 charges, which come back one by one\n\
         Shot costs more the longer you hold it. Let go at once and it is cancelled\n\
         Beam drains mana until you let go, or until there is none left\n\
         S  stun: ends every hold, and nothing works for 2 seconds\n\
         X  swap slots 1 and 4, also while you hold one of them",
    )
    .add_plugins(AbilitiesPlugin::<Ability, Slot>::new(defs))
    .add_systems(Startup, (setup, fill_slots).chain())
    .add_systems(
        FixedUpdate,
        (pay_for_beam, burn).chain().after(AbilitiesSystems),
    )
    .add_systems(
        Update,
        (keys, stun, react, fly, draw_scene, draw_slots, read_out).chain(),
    )
    .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let circle = meshes.add(Circle::new(1.0));
    let square = meshes.add(Rectangle::new(1.0, 1.0));
    let look = Look {
        circle: circle.clone(),
        bolt: materials.add(Ability::Bolt.color()),
        shot: materials.add(Ability::Shot.color()),
    };

    commands.spawn(Camera2d);
    commands.spawn((
        Caster {
            x: -400.0,
            stunned_for: 0.0,
        },
        Abilities::new(Ability::ALL),
        Mana(FULL_MANA),
        Mesh2d(circle.clone()),
        MeshMaterial2d(materials.add(palette::PLAYER)),
        Transform::from_xyz(-400.0, 0.0, 1.0).with_scale(Vec3::splat(40.0)),
    ));
    commands.spawn((
        Target {
            damage: 0.0,
            flash: 0.0,
        },
        Mesh2d(square.clone()),
        MeshMaterial2d(materials.add(palette::SURFACE)),
        Transform::from_xyz(TARGET_X, 0.0, 0.0).with_scale(Vec3::new(50.0, 160.0, 1.0)),
    ));
    commands.spawn((
        Orb,
        Mesh2d(circle),
        MeshMaterial2d(look.shot.clone()),
        Transform::from_scale(Vec3::ZERO),
    ));
    commands.spawn((
        BeamLine,
        Mesh2d(square),
        MeshMaterial2d(materials.add(Ability::Beam.color())),
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.insert_resource(look);

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(60),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(12),
            ..default()
        })
        .with_children(|column| {
            column
                .spawn((
                    Node {
                        width: px(426),
                        height: px(12),
                        ..default()
                    },
                    BackgroundColor(palette::SURFACE),
                ))
                .with_child((
                    ManaBar,
                    Node {
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(palette::PLAYER),
                ));
            column
                .spawn(Node {
                    column_gap: px(14),
                    ..default()
                })
                .with_children(|bar| {
                    for slot in Slot::ALL {
                        spawn_slot(bar, slot);
                    }
                });
        });
}

fn spawn_slot(bar: &mut ChildSpawnerCommands, slot: Slot) {
    let layer = |top, bottom, height| Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        left: px(0),
        top,
        bottom,
        height,
        ..default()
    };
    bar.spawn((
        slot,
        Node {
            width: px(96),
            height: px(96),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(3)),
            ..default()
        },
        BorderColor::default(),
        BackgroundColor(palette::SURFACE),
    ))
    .with_children(|icon| {
        icon.spawn((
            Shade(slot),
            layer(px(0), auto(), percent(0)),
            BackgroundColor(palette::BACKGROUND.with_alpha(0.75)),
        ));
        icon.spawn((
            Power(slot),
            layer(auto(), px(0), px(8)),
            BackgroundColor(palette::TEXT),
        ));
        icon.spawn((
            Text::default(),
            TextFont::from_font_size(15.0),
            TextLayout::justify(Justify::Center),
            TextColor(palette::TEXT),
        ));
    });
}

fn fill_slots(mut abilities: AbilitiesMut, caster: Single<Entity, With<Caster>>) {
    abilities.change(*caster, |abilities, _| {
        Slot::ALL
            .into_iter()
            .zip(Ability::ALL)
            .flat_map(|(slot, ability)| abilities.equip(slot, &ability))
            .collect::<Vec<_>>()
    });
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut abilities: AbilitiesMut,
    mut caster: Single<(Entity, &mut Caster, &mut Mana)>,
    mut log: ResMut<Log>,
) {
    let (entity, caster, mana) = &mut *caster;
    for (slot, key) in Slot::ALL.into_iter().zip(Slot::KEYS) {
        let Some(ability) = abilities.in_slot(*entity, &slot) else {
            continue;
        };
        if keys.just_pressed(key)
            && let Err(refusal) = abilities.activate(*entity, &ability, |cost| mana.pay(cost))
        {
            log.add(format!("{ability:?} refused: {refusal:?}"));
        }
        if keys.just_released(key) {
            abilities.release(*entity, &ability, |cost| mana.pay(cost));
        }
    }

    if keys.just_pressed(KeyCode::KeyX) {
        abilities.change(*entity, |abilities, _| abilities.swap(&Slot(0), &Slot(3)));
    }
    if keys.just_pressed(KeyCode::KeyS) {
        caster.stunned_for = STUN;
        log.add("stunned");
    }
}

fn stun(time: Res<Time>, mut abilities: AbilitiesMut, mut casters: Query<(Entity, &mut Caster)>) {
    for (entity, mut caster) in &mut casters {
        abilities.change(entity, |abilities, _| {
            abilities.set_enabled(caster.stunned_for <= 0.0)
        });
        caster.stunned_for = (caster.stunned_for - time.delta_secs()).max(0.0);
    }
}

fn pay_for_beam(
    time: Res<Time>,
    mut abilities: AbilitiesMut,
    mut casters: Query<(Entity, &mut Mana)>,
) {
    for (caster, mut mana) in &mut casters {
        abilities.pay_holds(caster, |_, cost| mana.pay(cost));
        mana.0 = (mana.0 + MANA_PER_SECOND * time.delta_secs()).min(FULL_MANA);
    }
}

/// After the payment, so that the beam never burns for free.
fn burn(time: Res<Time>, casters: Query<&Abilities>, mut target: Single<&mut Target>) {
    for abilities in &casters {
        if is_held(abilities, Ability::Beam) {
            target.damage += 30.0 * time.delta_secs();
            target.flash = 0.1;
        }
    }
}

fn is_held(abilities: &Abilities, ability: Ability) -> bool {
    abilities.get(&ability).is_some_and(|a| a.power().is_some())
}

fn react(
    mut messages: MessageReader<AbilityMessage>,
    mut casters: Query<(&mut Caster, &Transform)>,
    look: Res<Look>,
    mut commands: Commands,
    mut log: ResMut<Log>,
) {
    for AbilityMessage { entity, report } in messages.read() {
        let Ok((mut caster, at)) = casters.get_mut(*entity) else {
            continue;
        };
        log.add(match report.kind {
            AbilityReportKind::Activated { power } if power < 1.0 => {
                format!("{:?} Activated at {:.0}%", report.id, 100.0 * power)
            }
            AbilityReportKind::Activated { .. } => format!("{:?} Activated", report.id),
            AbilityReportKind::Recharged { charges } => {
                format!("{:?} Recharged: {charges}", report.id)
            }
            kind => format!("{:?} {kind:?}", report.id),
        });

        let AbilityReportKind::Activated { power } = report.kind else {
            continue;
        };
        let (damage, material) = match report.id {
            Ability::Bolt => (10.0, &look.bolt),
            Ability::Shot => (60.0 * power, &look.shot),
            Ability::Dash => {
                caster.x = if caster.x < -300.0 { -180.0 } else { -400.0 };
                continue;
            }
            Ability::Beam => continue,
        };
        commands.spawn((
            Missile { damage },
            Mesh2d(look.circle.clone()),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(at.translation.x + 55.0, 0.0, 2.0)
                .with_scale(Vec3::splat(size(damage))),
        ));
    }
}

fn size(damage: f32) -> f32 {
    6.0 + 0.4 * damage
}

fn fly(
    time: Res<Time>,
    mut missiles: Query<(Entity, &Missile, &mut Transform)>,
    mut target: Single<&mut Target>,
    mut commands: Commands,
) {
    for (entity, missile, mut transform) in &mut missiles {
        transform.translation.x += 900.0 * time.delta_secs();
        if transform.translation.x > TARGET_X - 25.0 {
            target.damage += missile.damage;
            target.flash = 0.15;
            commands.entity(entity).despawn();
        }
    }
}

fn draw_scene(
    time: Res<Time>,
    caster: Single<(
        &Caster,
        &Abilities,
        &MeshMaterial2d<ColorMaterial>,
        &mut Transform,
    )>,
    target: Single<(&mut Target, &MeshMaterial2d<ColorMaterial>)>,
    mut orb: Single<&mut Transform, (With<Orb>, Without<Caster>)>,
    beam: Single<
        (&mut Transform, &mut Visibility),
        (With<BeamLine>, Without<Orb>, Without<Caster>),
    >,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let (caster, abilities, material, mut at) = caster.into_inner();
    at.translation.x += (caster.x - at.translation.x) * (18.0 * time.delta_secs()).min(1.0);
    if let Some(mut material) = materials.get_mut(material) {
        material.color = if abilities.is_enabled() {
            palette::PLAYER
        } else {
            palette::MUTED
        };
    }

    let (mut target, material) = target.into_inner();
    target.flash = (target.flash - time.delta_secs()).max(0.0);
    if let Some(mut material) = materials.get_mut(material) {
        material.color = if target.flash > 0.0 {
            palette::TEXT
        } else {
            palette::SURFACE
        };
    }

    // Both are drawn from the state, so nothing is left behind when a hold ends, however it ends.
    let hand = at.translation.x + 55.0;
    let power = abilities.get(&Ability::Shot).and_then(|shot| shot.power());
    orb.translation = Vec3::new(hand, 0.0, 2.0);
    orb.scale = Vec3::splat(power.map_or(0.0, |power| size(60.0 * power)));

    let (mut line, mut visibility) = beam.into_inner();
    *visibility = if is_held(abilities, Ability::Beam) {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let length = TARGET_X - 25.0 - hand;
    line.translation = Vec3::new(hand + length / 2.0, 0.0, 1.0);
    line.scale = Vec3::new(length, 14.0, 1.0);
}

fn draw_slots(
    defs: Res<AbilityDefs<Ability>>,
    caster: Single<(&Abilities, &Mana)>,
    mut slots: Query<(&Slot, &Children, &mut BackgroundColor, &mut BorderColor)>,
    mut shades: Query<(&Shade, &mut Node)>,
    mut powers: Query<(&Power, &mut Node), Without<Shade>>,
    mut mana_bar: Single<&mut Node, (With<ManaBar>, Without<Shade>, Without<Power>)>,
    mut texts: Query<&mut Text>,
) {
    let (abilities, mana) = *caster;
    mana_bar.width = percent(100.0 * mana.0 / FULL_MANA);

    for (shade, mut node) in &mut shades {
        let left = abilities
            .in_slot(&shade.0)
            .map_or(0.0, |a| a.fraction_left());
        node.height = percent(100.0 * left as f32);
    }
    for (bar, mut node) in &mut powers {
        let power = abilities.in_slot(&bar.0).and_then(|a| a.power());
        node.width = percent(100.0 * power.unwrap_or(0.0));
    }
    for (slot, children, mut background, mut border) in &mut slots {
        let Some(ability) = abilities.in_slot(slot) else {
            continue;
        };
        let id = *ability.id();
        let Some(def) = defs.get(&id) else {
            continue;
        };
        let is_poor = def.hold.is_none() && mana.0 < def.cost;
        let is_held = ability.power().is_some();
        let is_usable = abilities.can_activate(&defs, &id).is_ok() && !is_poor;
        let strength = if is_held || is_usable { 0.5 } else { 0.12 };
        background.0 = id.color().with_alpha(strength);
        *border = BorderColor::all(if is_held {
            palette::TEXT
        } else {
            id.color().with_alpha(strength)
        });

        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                text.0 = format!("{}\n{id:?}", slot.0 + 1);
                if def.charges > 1 {
                    text.0 += &format!(" x{}", abilities.charges(&defs, &id));
                }
                if ability.remaining() > 0.0 {
                    text.0 += &format!("\n{:.1}", ability.remaining());
                }
            }
        }
    }
}

fn read_out(
    caster: Single<(&Caster, &Mana)>,
    target: Single<&Target>,
    mut readout: ResMut<Readout>,
) {
    let (caster, mana) = *caster;
    readout.0 = format!("Mana {:.0}\nDamage {:.0}", mana.0, target.damage);
    if caster.stunned_for > 0.0 {
        readout.0 += &format!("\nStunned {:.1}", caster.stunned_for);
    }
}
