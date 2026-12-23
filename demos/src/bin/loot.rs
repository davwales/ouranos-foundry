//! Open chests, and see how often each item drops against how often it should.

use bevy::prelude::*;
use demos::{Log, Readout, demo, palette};
use ouranos_loot::{Loot, LootEntry, LootTable, LootTableError};
use ouranos_rng::{Draw, SeededRng};

const ITEMS: usize = Item::ALL.len();
const PRACTICE: u32 = 20_000;

const CHEST: Vec2 = Vec2::new(-200.0, -230.0);
const PIECE: f32 = 16.0;
const COLUMNS: usize = 41;
const HIGHEST: usize = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Coins,
    Potion,
    Sword,
    Shield,
    Crown,
}

impl Item {
    const ALL: [Self; 5] = [
        Self::Coins,
        Self::Potion,
        Self::Sword,
        Self::Shield,
        Self::Crown,
    ];

    fn rarity(self) -> (&'static str, Color) {
        match self {
            Self::Coins => ("common", palette::MUTED),
            Self::Potion => ("uncommon", palette::FRIEND),
            Self::Sword => ("rare", palette::PLAYER),
            Self::Shield => ("epic", palette::MAGIC),
            Self::Crown => ("legendary", palette::ACCENT),
        }
    }

    fn needs_luck(self) -> bool {
        matches!(self, Self::Sword | Self::Shield | Self::Crown)
    }
}

/// The tables of the game. This one has a single table.
#[derive(Resource)]
struct Chest(LootTable<Item>);

#[derive(Resource)]
struct Player {
    luck: f32,
    level: u32,
}

#[derive(Resource)]
struct LootRng(SeededRng);

/// How many chests had each item in them, and the share that should.
#[derive(Resource, Default)]
struct Tally {
    opened: u32,
    had: [u32; ITEMS],
    expected: [f32; ITEMS],
}

/// How many pieces lie in each column of the pile.
#[derive(Resource)]
struct Pile([usize; COLUMNS]);

#[derive(Component)]
struct Piece {
    to: Vec2,
    age: f32,
}

#[derive(Component)]
struct Lid {
    open: f32,
}

#[derive(Component)]
struct Bar(usize);

#[derive(Component)]
struct Mark(usize);

#[derive(Component)]
struct Numbers(usize);

fn chest() -> Result<LootTable<Item>, LootTableError> {
    let gear = LootTable::pick_distinct(
        1..=2,
        [
            (6.0, LootEntry::One(Item::Sword)),
            (3.0, LootEntry::One(Item::Shield)),
            (1.0, LootEntry::One(Item::Crown)),
        ],
    )?;
    LootTable::chances([
        (1.0, LootEntry::Many(Item::Coins, 2..=6)),
        (0.4, LootEntry::One(Item::Potion)),
        (0.15, LootEntry::Table(gear)),
    ])
}

fn open(chest: &Chest, player: &Player, rng: &mut SeededRng) -> Vec<Loot<Item>> {
    chest.0.roll_with(rng, |item, weight| match item {
        Item::Crown if player.level < 10 => 0.0,
        item if item.needs_luck() => weight * player.luck,
        _ => weight,
    })
}

fn main() {
    demo(
        "Loot",
        "Space  open a chest: always coins, 40% a potion, 15% one or two pieces of gear\n\
         M  open a thousand more, without the mess\n\
         Up Down  luck: makes gear likelier, and the nested gear table with it\n\
         L  level 1 or 10: below 10 there are no crowns, so other gear takes their share\n\
         R  start over",
    )
    .insert_resource(Chest(chest().expect("the chest is defined above")))
    .insert_resource(Player {
        luck: 1.0,
        level: 10,
    })
    .insert_resource(LootRng(SeededRng::new(42, 1)))
    .insert_resource(Pile([0; COLUMNS]))
    .init_resource::<Tally>()
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (
            change_player,
            expect.run_if(resource_changed::<Player>),
            open_chests,
            fly,
            show_tally,
        )
            .chain(),
    )
    .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);
    let mut block = |size: Vec2, color: Color| {
        (
            Mesh2d(meshes.add(Rectangle::from_size(size))),
            MeshMaterial2d(materials.add(color)),
        )
    };
    let wood = Color::srgb(0.47, 0.33, 0.24);
    commands.spawn((
        block(vec2(COLUMNS as f32 * PIECE + 40.0, 4.0), palette::SURFACE),
        Transform::from_translation((CHEST - Vec2::Y * 2.0).extend(0.0)),
    ));
    commands.spawn((
        block(vec2(110.0, 58.0), wood),
        Transform::from_translation((CHEST + Vec2::Y * 29.0).extend(0.0)),
    ));
    commands.spawn((
        Lid { open: 0.0 },
        block(vec2(118.0, 22.0), wood.lighter(0.06)),
        Transform::default(),
        children![(
            block(vec2(16.0, 18.0), palette::ACCENT),
            Transform::from_xyz(0.0, -8.0, 0.1),
        )],
    ));

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            right: px(24),
            top: px(24),
            width: px(420),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            ..default()
        })
        .with_children(|panel| {
            panel.spawn((
                Text::new("Chests with it in them, and in white what to expect"),
                TextFont::from_font_size(14.0),
                TextColor(palette::MUTED),
            ));
            for (index, item) in Item::ALL.into_iter().enumerate() {
                let (_, color) = item.rarity();
                panel.spawn((
                    Numbers(index),
                    Text::default(),
                    TextFont::from_font_size(16.0),
                    TextColor(color),
                ));
                panel
                    .spawn((
                        Node {
                            height: px(12),
                            ..default()
                        },
                        BackgroundColor(palette::SURFACE),
                    ))
                    .with_children(|track| {
                        track.spawn((Bar(index), Node::default(), BackgroundColor(color)));
                        track.spawn((
                            Mark(index),
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(3),
                                top: px(-3),
                                bottom: px(-3),
                                ..default()
                            },
                            BackgroundColor(palette::TEXT),
                        ));
                    });
            }
        });
}

fn change_player(
    keys: Res<ButtonInput<KeyCode>>,
    mut player: ResMut<Player>,
    mut log: ResMut<Log>,
) {
    let times = match () {
        () if keys.just_pressed(KeyCode::ArrowUp) => 2.0,
        () if keys.just_pressed(KeyCode::ArrowDown) => 0.5,
        () => 1.0,
    };
    let luck = (player.luck * times).clamp(0.25, 8.0);
    if luck != player.luck {
        player.luck = luck;
        log.add(format!("luck x{luck}, counting again"));
    }
    if keys.just_pressed(KeyCode::KeyL) {
        player.level = 11 - player.level;
        log.add(format!("level {}, counting again", player.level));
    }
    if keys.just_pressed(KeyCode::KeyR) {
        player.set_changed();
        log.add("counting again");
    }
}

/// The odds, from opening many chests that nobody sees.
fn expect(
    mut commands: Commands,
    chest: Res<Chest>,
    player: Res<Player>,
    pieces: Query<Entity, With<Piece>>,
    mut pile: ResMut<Pile>,
    mut tally: ResMut<Tally>,
) {
    *tally = Tally::default();
    let mut rng = SeededRng::new(0, 0);
    for _ in 0..PRACTICE {
        tally.count(&open(&chest, &player, &mut rng));
    }
    *tally = Tally {
        expected: tally.shares(),
        ..default()
    };

    sweep(&mut commands, &pieces, &mut pile);
}

impl Tally {
    fn count(&mut self, drops: &[Loot<Item>]) {
        self.opened += 1;
        for (had, item) in self.had.iter_mut().zip(Item::ALL) {
            *had += u32::from(drops.iter().any(|loot| loot.item == item));
        }
    }

    fn shares(&self) -> [f32; ITEMS] {
        self.had.map(|had| had as f32 / self.opened.max(1) as f32)
    }
}

fn sweep(commands: &mut Commands, pieces: &Query<Entity, With<Piece>>, pile: &mut Pile) {
    for piece in pieces {
        commands.entity(piece).despawn();
    }
    pile.0 = [0; COLUMNS];
}

fn open_chests(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    chest: Res<Chest>,
    player: Res<Player>,
    pieces: Query<Entity, With<Piece>>,
    mut rng: ResMut<LootRng>,
    mut pile: ResMut<Pile>,
    mut tally: ResMut<Tally>,
    mut lid: Single<&mut Lid>,
    mut log: ResMut<Log>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        for _ in 0..1_000 {
            tally.count(&open(&chest, &player, &mut rng.0));
        }
        log.add("a thousand chests");
    }
    if !keys.just_pressed(KeyCode::Space) {
        return;
    }

    let drops = open(&chest, &player, &mut rng.0);
    tally.count(&drops);
    lid.open = 1.0;
    let names = drops.iter().map(|loot| match loot.quantity {
        1 => format!("{:?}", loot.item),
        many => format!("{many} {:?}", loot.item),
    });
    log.add(names.collect::<Vec<_>>().join(", "));

    if pile.0.iter().any(|&height| height >= HIGHEST) {
        sweep(&mut commands, &pieces, &mut pile);
    }
    for Loot { item, quantity } in drops {
        let mesh = if item == Item::Coins {
            meshes.add(Circle::new(PIECE * 0.45))
        } else {
            meshes.add(Rectangle::new(PIECE - 2.0, PIECE - 2.0))
        };
        let material = materials.add(item.rarity().1);
        for _ in 0..quantity {
            // Two dice, so that the pile is highest in the middle.
            let half = COLUMNS as i32 / 2;
            let column = (rng.0.int(0..=half) + rng.0.int(0..=half)) as usize;
            let height = &mut pile.0[column];
            let across = (column as f32 - half as f32) * PIECE;
            let to = CHEST + vec2(across, (*height as f32 + 0.5) * PIECE);
            *height += 1;
            commands.spawn((
                Piece { to, age: 0.0 },
                Mesh2d(mesh.clone()),
                MeshMaterial2d(material.clone()),
                Transform::from_translation(CHEST.extend(-1.0)),
            ));
        }
    }
}

fn fly(
    time: Res<Time>,
    mut pieces: Query<(&mut Piece, &mut Transform)>,
    mut lid: Single<(&mut Lid, &mut Transform), Without<Piece>>,
) {
    let from = CHEST + Vec2::Y * 60.0;
    for (mut piece, mut transform) in &mut pieces {
        piece.age = (piece.age + time.delta_secs() / 0.6).min(1.0);
        let arc = Vec2::Y * 170.0 * 4.0 * piece.age * (1.0 - piece.age);
        transform.translation = (from.lerp(piece.to, piece.age) + arc).extend(1.0);
    }

    let (lid, transform) = &mut *lid;
    lid.open = (lid.open - time.delta_secs() / 0.5).max(0.0);
    transform.translation = (CHEST + Vec2::Y * (66.0 + 26.0 * lid.open)).extend(0.5);
}

fn show_tally(
    tally: Res<Tally>,
    player: Res<Player>,
    mut bars: Query<(&Bar, &mut Node), Without<Mark>>,
    mut marks: Query<(&Mark, &mut Node)>,
    mut numbers: Query<(&Numbers, &mut Text)>,
    mut readout: ResMut<Readout>,
) {
    let shares = tally.shares();
    for (bar, mut node) in &mut bars {
        node.width = percent(100.0 * shares[bar.0]);
    }
    for (mark, mut node) in &mut marks {
        node.left = percent(99.0 * tally.expected[mark.0]);
    }
    for (Numbers(index), mut text) in &mut numbers {
        let item = Item::ALL[*index];
        text.0 = format!(
            "{item:?} ({}): {:.1}%, about {:.1}% expected",
            item.rarity().0,
            100.0 * shares[*index],
            100.0 * tally.expected[*index],
        );
    }
    readout.0 = format!(
        "Luck x{}    Level {}    Chests opened {}",
        player.luck, player.level, tally.opened
    );
}
