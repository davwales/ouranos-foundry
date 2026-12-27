//! A chest, a bag that gets heavy, and what the hero wears. Items go from slot to slot, dragged with
//! the mouse or carried with the keys.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use demos::{Log, Readout, demo, palette};
use ouranos_inventory::{InventoryPlugin, ItemDef, ItemDefs, SlotRule, Stack};
use ouranos_loot::{LootEntry, LootTable, LootTableError};
use ouranos_rng::SeededRng;

const SLOT: f32 = 76.0;
const GAP: f32 = 6.0;
const MOST_WEIGHT: u32 = 40;
const CHEST_SLOTS: usize = 12;
const BAG_SLOTS: usize = 15;

/// In the order that sorting puts them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Sword,
    Helmet,
    Shield,
    Potion,
    Arrows,
    Iron,
    Coins,
}

impl Item {
    fn weight(self) -> u32 {
        match self {
            Self::Coins | Self::Arrows => 0,
            Self::Potion => 1,
            Self::Iron => 2,
            Self::Sword => 3,
            Self::Helmet => 4,
            Self::Shield => 5,
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Sword => palette::PLAYER,
            Self::Helmet => palette::MAGIC,
            Self::Shield => palette::FRIEND,
            Self::Potion => palette::ENEMY,
            Self::Arrows => Color::srgb(0.80, 0.60, 0.42),
            Self::Iron => palette::MUTED,
            Self::Coins => palette::ACCENT,
        }
    }
}

/// What the slots of an inventory accept in this game.
#[derive(Clone, Debug, Default, PartialEq)]
enum Accepts {
    #[default]
    Anything,
    Worn,
    UpToWeight(u32),
}

/// What each slot of the hero is for.
const WORN: [Item; 3] = [Item::Helmet, Item::Sword, Item::Shield];

impl SlotRule<Item> for Accepts {
    fn most(&self, slot: usize, item: &Item, others: &[Option<Stack<Item>>]) -> u32 {
        match self {
            Self::Anything => u32::MAX,
            Self::Worn => u32::from(WORN.get(slot) == Some(item)),
            Self::UpToWeight(limit) => limit
                .saturating_sub(weight(others))
                .checked_div(item.weight())
                .unwrap_or(u32::MAX),
        }
    }
}

fn weight(slots: &[Option<Stack<Item>>]) -> u32 {
    let stacks = slots.iter().flatten();
    stacks.map(|stack| stack.item.weight() * stack.count).sum()
}

type Inventory = ouranos_inventory::Inventory<Item, Accepts>;
type InventoryMut<'w, 's> = ouranos_inventory::InventoryMut<'w, 's, Item, Accepts>;
type InventoryMessage = ouranos_inventory::InventoryMessage<Item>;

/// Whose inventory it is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Whose {
    Chest,
    Bag,
    Hero,
}

#[derive(Resource)]
struct Treasure {
    table: LootTable<Item>,
    rng: SeededRng,
}

/// A slot of an inventory, and the node that shows it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    entity: Entity,
    slot: usize,
}

impl Spot {
    fn place(self) -> (Entity, usize) {
        (self.entity, self.slot)
    }
}

/// The slot that the mouse or the keys are on.
#[derive(Resource, Default)]
struct Cursor {
    spot: Option<Spot>,
    /// Whether the mouse is on it, and not beside the slots.
    by_mouse: bool,
}

/// What is being carried. It stays in its slot until it is put down, so it can't get lost.
#[derive(Resource, Default)]
struct Hand(Option<(Spot, Stack<Item>)>);

#[derive(Component)]
struct Label;

#[derive(Component)]
struct Count;

/// What is in the hand, drawn beside the cursor.
#[derive(Component)]
struct Carried;

fn treasure() -> Result<LootTable<Item>, LootTableError> {
    let gear = LootTable::pick_distinct(
        1..=3,
        [
            (1.0, LootEntry::One(Item::Sword)),
            (1.0, LootEntry::One(Item::Helmet)),
            (1.0, LootEntry::One(Item::Shield)),
        ],
    )?;
    LootTable::chances([
        (1.0, LootEntry::Many(Item::Iron, 6..=14)),
        (0.9, LootEntry::Many(Item::Potion, 3..=9)),
        (0.8, LootEntry::Many(Item::Arrows, 10..=30)),
        (1.0, LootEntry::Many(Item::Coins, 10..=60)),
        (1.0, LootEntry::Table(gear)),
    ])
}

fn main() {
    let defs = ItemDefs::new([
        (Item::Sword, ItemDef::single()),
        (Item::Helmet, ItemDef::single()),
        (Item::Shield, ItemDef::single()),
        (Item::Potion, ItemDef::stacks_to(5)),
        (Item::Arrows, ItemDef::stacks_to(20)),
        (Item::Iron, ItemDef::stacks_to(10)),
        (Item::Coins, ItemDef::unlimited()),
    ]);
    demo(
        "Inventory",
        "Left button  drag a stack to another slot. The right button drags half of it\n\
         W A S D  go from slot to slot    J  pick up a stack, and put it down    K  half of it\n\
         E  take all from the chest    R  fill the chest again    T  sort the bag\n\
         Q  drink the potion you are on",
    )
    .add_plugins(InventoryPlugin::<Item, Accepts>::new(
        defs.expect("the items are defined above"),
    ))
    .insert_resource(Treasure {
        table: treasure().expect("the treasure is defined above"),
        rng: SeededRng::new(68, 1),
    })
    .init_resource::<Cursor>()
    .init_resource::<Hand>()
    .add_systems(Startup, (setup, fill_chest).chain())
    .add_systems(
        Update,
        (
            point,
            carry,
            fill_chest.run_if(pressed(KeyCode::KeyR)),
            take_all.run_if(pressed(KeyCode::KeyE)),
            sort_bag.run_if(pressed(KeyCode::KeyT)),
            drink.run_if(pressed(KeyCode::KeyQ)),
            tell,
            (draw_slots, draw_hand, show_weight),
        )
            .chain(),
    )
    .run();
}

fn pressed(key: KeyCode) -> impl FnMut(Res<ButtonInput<KeyCode>>) -> bool + Clone {
    move |keys| keys.just_pressed(key)
}

fn setup(mut commands: Commands, mut cursor: ResMut<Cursor>) {
    commands.spawn(Camera2d);

    let chest = commands
        .spawn((Whose::Chest, Inventory::new(CHEST_SLOTS)))
        .id();
    let bag = Inventory::new(BAG_SLOTS).with_rule(Accepts::UpToWeight(MOST_WEIGHT));
    let bag = commands.spawn((Whose::Bag, bag)).id();
    // What is worn is an entity of its own, or taking and sorting would mix it with the bag.
    let hero = Inventory::new(WORN.len()).with_rule(Accepts::Worn);
    let hero = commands.spawn((Whose::Hero, hero, ChildOf(bag))).id();
    cursor.spot = Some(Spot {
        entity: chest,
        slot: 0,
    });

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: px(150),
            top: px(210),
            column_gap: px(56),
            ..default()
        })
        .with_children(|row| {
            for (title, entity, slots, columns) in [
                ("Chest", chest, CHEST_SLOTS, 3),
                ("Bag", bag, BAG_SLOTS, 5),
                ("Worn", hero, WORN.len(), 1),
            ] {
                let width = columns as f32 * (SLOT + GAP) - GAP;
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(title),
                        TextFont::from_font_size(20.0),
                        TextColor(palette::TEXT),
                    ));
                    panel
                        .spawn(Node {
                            width: px(width),
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: px(GAP),
                            row_gap: px(GAP),
                            ..default()
                        })
                        .with_children(|grid| {
                            for slot in 0..slots {
                                grid.spawn((Spot { entity, slot }, tile()));
                            }
                        });
                });
            }
        });

    commands.spawn((Carried, GlobalZIndex(1), tile()));
}

fn tile() -> impl Bundle {
    (
        Node {
            width: px(SLOT),
            height: px(SLOT),
            padding: UiRect::all(px(6)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(6)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        BackgroundColor(palette::SURFACE),
        BorderColor::all(palette::SURFACE),
        children![
            (
                Label,
                Text::default(),
                TextFont::from_font_size(14.0),
                TextColor(palette::MUTED),
            ),
            (
                Count,
                Text::default(),
                TextFont::from_font_size(20.0),
                TextColor(palette::TEXT),
                Node {
                    align_self: AlignSelf::End,
                    ..default()
                },
            ),
        ],
    )
}

fn point(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    spots: Query<(&Spot, &ComputedNode, &UiGlobalTransform)>,
    mut cursor: ResMut<Cursor>,
    mut mouse_was_at: Local<Option<Vec2>>,
) {
    let mouse = window.physical_cursor_position();
    // A mouse that lies still doesn't take the cursor back from the keys.
    if mouse != *mouse_was_at {
        *mouse_was_at = mouse;
        let under = spots
            .iter()
            .find(|(_, node, place)| mouse.is_some_and(|at| node.contains_point(**place, at)));
        cursor.by_mouse = under.is_some();
        if let Some((spot, ..)) = under {
            cursor.spot = Some(*spot);
        }
    }

    let step = [
        (KeyCode::KeyW, Vec2::NEG_Y),
        (KeyCode::KeyA, Vec2::NEG_X),
        (KeyCode::KeyS, Vec2::Y),
        (KeyCode::KeyD, Vec2::X),
    ]
    .into_iter()
    .find(|(key, _)| keys.just_pressed(*key));
    let here = spots.iter().find(|(spot, ..)| Some(**spot) == cursor.spot);
    if let (Some((_, step)), Some((_, _, here))) = (step, here) {
        // The nearest slot that way, and rather one straight ahead than one to the side.
        let nearest = spots
            .iter()
            .filter_map(|(spot, _, there)| {
                let way = there.translation - here.translation;
                let (ahead, aside) = (way.dot(step), way.dot(step.perp()).abs());
                (ahead > 1.0 && ahead > aside).then_some((spot, ahead + 2.0 * aside))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((spot, _)) = nearest {
            cursor.spot = Some(*spot);
        }
    }
}

/// Picks up and puts down. A button carries for as long as it is held, and a key until the next one.
fn carry(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Res<Cursor>,
    mut hand: ResMut<Hand>,
    mut inventories: InventoryMut,
    mut log: ResMut<Log>,
) {
    let buttons = [MouseButton::Left, MouseButton::Right];
    let by_key = keys.any_just_pressed([KeyCode::KeyJ, KeyCode::KeyK]);
    let released = mouse.any_just_released(buttons);

    if let Some((from, stack)) = &hand.0
        && (by_key || released)
    {
        let to = cursor.spot.filter(|_| by_key || cursor.by_mouse);
        if let Some(to) = to.filter(|to| to != from)
            && !put_down(&mut inventories, *from, to, stack)
        {
            log.add(format!("{:?} can't go there", stack.item));
        }
        hand.0 = None;
        return;
    }

    let clicked = cursor.by_mouse && mouse.any_just_pressed(buttons);
    let half = keys.just_pressed(KeyCode::KeyK) || mouse.just_pressed(MouseButton::Right);
    if let Some(spot) = cursor.spot.filter(|_| by_key || clicked)
        && let Some(stack) = inventories
            .get(spot.entity)
            .and_then(|it| it.get(spot.slot))
    {
        let mut stack = *stack;
        if half {
            stack.count = stack.count.div_ceil(2);
        }
        hand.0 = Some((spot, stack));
    }
}

/// Moves what fits. A whole stack that lands on another item changes places with it.
fn put_down(inventories: &mut InventoryMut, from: Spot, to: Spot, stack: &Stack<Item>) -> bool {
    let there = inventories
        .get(from.entity)
        .and_then(|it| it.get(from.slot));
    let is_whole = there == Some(stack);
    inventories.move_to(from.place(), to.place(), stack.count) > 0
        || is_whole && inventories.swap(from.place(), to.place())
}

fn find(all: &Query<(Entity, &Whose)>, whose: Whose) -> Entity {
    let found = all.iter().find(|(_, it)| **it == whose);
    found.expect("setup spawns all three").0
}

fn fill_chest(
    all: Query<(Entity, &Whose)>,
    mut hand: ResMut<Hand>,
    mut treasure: ResMut<Treasure>,
    mut inventories: InventoryMut,
) {
    let Treasure { table, rng } = &mut *treasure;
    let drops = table.roll(rng);
    // One change, so what was there and comes again is not announced twice.
    inventories.change(find(&all, Whose::Chest), |chest, defs| {
        for slot in 0..chest.slots().len() {
            chest.take(slot, u32::MAX);
        }
        for loot in drops {
            let left = chest.add(defs, loot.item, loot.quantity);
            assert_eq!(left, 0, "the treasure needs ten slots at most");
        }
    });
    hand.0 = None;
}

fn take_all(
    all: Query<(Entity, &Whose)>,
    mut hand: ResMut<Hand>,
    mut inventories: InventoryMut,
    mut log: ResMut<Log>,
) {
    let (chest, bag) = (find(&all, Whose::Chest), find(&all, Whose::Bag));
    let stacks = inventories.get(chest).map(|chest| chest.slots().to_vec());
    let mut is_all = true;
    for (slot, stack) in stacks.unwrap_or_default().into_iter().enumerate() {
        if let Some(stack) = stack {
            let left = inventories.add(bag, stack.item, stack.count);
            inventories.take(chest, slot, stack.count - left);
            is_all &= left == 0;
        }
    }
    if !is_all {
        log.add("the rest is too much for the bag");
    }
    hand.0 = None;
}

fn sort_bag(all: Query<(Entity, &Whose)>, mut hand: ResMut<Hand>, mut inventories: InventoryMut) {
    inventories.sort(find(&all, Whose::Bag));
    hand.0 = None;
}

fn drink(
    cursor: Res<Cursor>,
    mut hand: ResMut<Hand>,
    mut inventories: InventoryMut,
    mut log: ResMut<Log>,
) {
    let Some(Spot { entity, slot }) = cursor.spot else {
        return;
    };
    let item = inventories.get(entity).and_then(|it| it.get(slot));
    if item.is_some_and(|stack| stack.item == Item::Potion) {
        inventories.take(entity, slot, 1);
        log.add("gulp");
        hand.0 = None;
    }
}

fn tell(mut messages: MessageReader<InventoryMessage>, whose: Query<&Whose>, mut log: ResMut<Log>) {
    for InventoryMessage { entity, report } in messages.read() {
        let Ok(whose) = whose.get(*entity) else {
            continue;
        };
        let (item, before, after) = (report.id, report.before, report.after);
        log.add(match before == after {
            true => format!("{whose:?}: {item:?} changed slots"),
            false => format!("{whose:?}: {item:?} {before} > {after}"),
        });
    }
}

fn draw_slots(
    inventories: Query<(&Inventory, &Whose)>,
    cursor: Res<Cursor>,
    hand: Res<Hand>,
    mut spots: Query<(&Spot, &Children, &mut BackgroundColor, &mut BorderColor)>,
    mut labels: Query<(&mut Text, &mut TextColor), With<Label>>,
    mut counts: Query<&mut Text, (With<Count>, Without<Label>)>,
) {
    for (spot, children, mut background, mut border) in &mut spots {
        let Ok((inventory, whose)) = inventories.get(spot.entity) else {
            continue;
        };
        let mut stack = inventory.get(spot.slot).copied();
        if let (Some((from, carried)), Some(stack)) = (&hand.0, &mut stack)
            && from == spot
        {
            stack.count = stack.count.saturating_sub(carried.count);
        }
        let empty = match whose {
            Whose::Hero => format!("{:?}", WORN[spot.slot]),
            _ => String::new(),
        };
        let is_here = cursor.spot == Some(*spot);
        *border = BorderColor::all(if is_here { palette::TEXT } else { Color::NONE });
        draw_stack(
            stack,
            empty,
            children,
            &mut background,
            &mut labels,
            &mut counts,
        );
    }
}

fn draw_stack(
    stack: Option<Stack<Item>>,
    empty: String,
    children: &Children,
    background: &mut BackgroundColor,
    labels: &mut Query<(&mut Text, &mut TextColor), With<Label>>,
    counts: &mut Query<&mut Text, (With<Count>, Without<Label>)>,
) {
    let stack = stack.filter(|stack| stack.count > 0);
    let color = stack.map(|stack| stack.item.color());
    background.0 = match color {
        Some(color) => palette::SURFACE.mix(&color, 0.3),
        None => palette::SURFACE,
    };
    for child in children {
        if let Ok((mut text, mut text_color)) = labels.get_mut(*child) {
            text.0 = stack.map_or(empty.clone(), |stack| format!("{:?}", stack.item));
            text_color.0 = color.unwrap_or(palette::MUTED.with_alpha(0.5));
        }
        if let Ok(mut text) = counts.get_mut(*child) {
            let many = stack.filter(|stack| stack.count > 1);
            text.0 = many.map_or(String::new(), |stack| stack.count.to_string());
        }
    }
}

/// At the mouse, or a little above the slot that the keys are on.
fn draw_hand(
    window: Single<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Res<Cursor>,
    hand: Res<Hand>,
    spots: Query<(&Spot, &ComputedNode, &UiGlobalTransform)>,
    carried: Single<
        (&mut Node, &mut Visibility, &Children, &mut BackgroundColor),
        (With<Carried>, Without<Spot>),
    >,
    mut labels: Query<(&mut Text, &mut TextColor), With<Label>>,
    mut counts: Query<&mut Text, (With<Count>, Without<Label>)>,
) {
    let (mut node, mut visibility, children, mut background) = carried.into_inner();
    let Some((_, stack)) = &hand.0 else {
        *visibility = Visibility::Hidden;
        return;
    };
    let is_dragged = mouse.any_pressed([MouseButton::Left, MouseButton::Right]);
    let slot = spots.iter().find(|(spot, ..)| Some(**spot) == cursor.spot);
    let above = slot.map(|(_, node, place)| {
        place.translation * node.inverse_scale_factor - Vec2::new(-10.0, 22.0)
    });
    let at = window.cursor_position().filter(|_| is_dragged).or(above);
    if let Some(at) = at {
        node.position_type = PositionType::Absolute;
        node.left = px(at.x - SLOT / 2.0);
        node.top = px(at.y - SLOT / 2.0);
        *visibility = Visibility::Inherited;
    }
    draw_stack(
        Some(*stack),
        String::new(),
        children,
        &mut background,
        &mut labels,
        &mut counts,
    );
}

fn show_weight(all: Query<(&Whose, &Inventory)>, mut readout: ResMut<Readout>) {
    let Some((_, bag)) = all.iter().find(|(whose, _)| **whose == Whose::Bag) else {
        return;
    };
    let limit = match bag.rule() {
        Accepts::UpToWeight(limit) => limit,
        _ => return,
    };
    readout.0 = format!(
        "The bag weighs {} of {limit}. Coins and arrows weigh nothing.",
        weight(bag.slots()),
    );
}
