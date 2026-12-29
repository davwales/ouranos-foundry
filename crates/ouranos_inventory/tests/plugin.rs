//! The plugin: changing inventories from any system, and announcing every change.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;
use ouranos_inventory::{InventoryPlugin, InventoryReport, ItemDef, ItemDefs, SlotRule, Stack};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Gold,
    Potion,
    Sword,
    Undefined,
}

/// Slots that take only swords, if it says so.
#[derive(Clone, Debug, Default, PartialEq)]
struct Rack(bool);

impl SlotRule<Item> for Rack {
    fn most(&self, _: usize, item: &Item, _: &[Option<Stack<Item>>]) -> u32 {
        if self.0 && *item != Item::Sword {
            0
        } else {
            u32::MAX
        }
    }
}

type Inventory = ouranos_inventory::Inventory<Item, Rack>;
type InventoryMut<'w, 's> = ouranos_inventory::InventoryMut<'w, 's, Item, Rack>;
type InventoryMessage = ouranos_inventory::InventoryMessage<Item>;

#[derive(Resource, Default)]
struct Seen(Vec<(Entity, Item, u32, u32)>);

#[derive(Resource, Default)]
struct Changes(u32);

fn app() -> (App, Entity, Entity) {
    let defs = ItemDefs::new([
        (Item::Gold, ItemDef::unlimited()),
        (Item::Potion, ItemDef::stacks_to(10)),
        (Item::Sword, ItemDef::single()),
    ]);
    let mut app = App::new();
    app.add_plugins(InventoryPlugin::<Item, Rack>::new(defs.unwrap()))
        .init_resource::<Seen>()
        .init_resource::<Changes>()
        .add_systems(
            Update,
            |mut messages: MessageReader<InventoryMessage>, mut seen: ResMut<Seen>| {
                seen.0.extend(messages.read().map(|message| {
                    let InventoryReport { id, before, after } = message.report;
                    (message.entity, id, before, after)
                }));
            },
        )
        .add_systems(
            Last,
            |changed: Query<(), Changed<Inventory>>, mut changes: ResMut<Changes>| {
                changes.0 += changed.iter().count() as u32;
            },
        );
    let bag = app.world_mut().spawn(Inventory::new(4)).id();
    let rack = Inventory::new(2).with_rule(Rack(true));
    let rack = app.world_mut().spawn(rack).id();
    app.update();
    app.world_mut().resource_mut::<Changes>().0 = 0;
    (app, bag, rack)
}

/// Runs a system, and takes what was announced and how many inventories were marked as changed.
fn run<M>(
    app: &mut App,
    system: impl IntoSystem<(), (), M> + 'static,
) -> (Vec<(Entity, Item, u32, u32)>, u32) {
    app.world_mut().run_system_once(system).unwrap();
    app.update();
    let seen = core::mem::take(&mut app.world_mut().resource_mut::<Seen>().0);
    let changes = core::mem::take(&mut app.world_mut().resource_mut::<Changes>().0);
    (seen, changes)
}

#[test]
fn nothing_changes_until_the_definitions_are_there() {
    let mut app = App::new();
    app.add_plugins(InventoryPlugin::<Item, Rack>::without_defs());
    let defs = ItemDefs::new([(Item::Potion, ItemDef::stacks_to(10))]).unwrap();
    let mut loaded = Inventory::new(2);
    assert_eq!(loaded.add(&defs, Item::Potion, 5), 0);
    let [bag, chest] = [loaded.clone(), Inventory::new(2)].map(|it| app.world_mut().spawn(it).id());
    app.world_mut()
        .run_system_once(move |mut inventories: InventoryMut| {
            assert_eq!(inventories.add(bag, Item::Potion, 3), 3);
            assert_eq!(inventories.remove(bag, &Item::Potion, 3), 0);
            assert_eq!(inventories.move_to((bag, 0), (chest, 0), 3), 0);
            assert_eq!(inventories.get(bag), Some(&loaded));
        })
        .unwrap();

    app.insert_resource(defs);
    app.world_mut()
        .run_system_once(move |mut inventories: InventoryMut| {
            assert_eq!(inventories.move_to((bag, 0), (chest, 0), 3), 3);
        })
        .unwrap();
}

#[test]
fn every_change_is_announced_in_the_order_it_happened() {
    let (mut app, bag, _) = app();
    let (seen, _) = run(&mut app, move |mut inventories: InventoryMut| {
        assert_eq!(inventories.add(bag, Item::Potion, 12), 0);
        assert_eq!(inventories.add(bag, Item::Gold, 5), 0);
        assert_eq!(inventories.remove(bag, &Item::Potion, 3), 3);
        assert_eq!(inventories.take(bag, 0, 1).unwrap().count, 1);
        assert_eq!(inventories.split(bag, 0, 2), Some(1));
        assert_eq!(inventories.move_to((bag, 1), (bag, 3), 1), 1);
        assert!(inventories.swap((bag, 0), (bag, 2)));
        assert!(inventories.sort(bag));
    });

    let expected = [
        (bag, Item::Potion, 0, 12),
        (bag, Item::Gold, 0, 5),
        (bag, Item::Potion, 12, 9),
        (bag, Item::Potion, 9, 8),
        // From here on, they only change slots.
        (bag, Item::Potion, 8, 8),
        (bag, Item::Potion, 8, 8),
        (bag, Item::Gold, 5, 5),
        (bag, Item::Potion, 8, 8),
        (bag, Item::Potion, 8, 8),
    ];
    assert_eq!(seen, expected);
}

#[test]
fn a_move_between_two_entities_is_announced_for_both() {
    let (mut app, bag, rack) = app();
    run(&mut app, move |mut inventories: InventoryMut| {
        assert_eq!(inventories.add(bag, Item::Gold, 5), 0);
        assert_eq!(inventories.add(bag, Item::Sword, 1), 0);
    });

    let (seen, changes) = run(&mut app, move |mut inventories: InventoryMut| {
        assert_eq!(inventories.move_to((bag, 1), (rack, 0), 1), 1);
    });
    let expected = [(bag, Item::Sword, 1, 0), (rack, Item::Sword, 0, 1)];
    assert_eq!((seen, changes), (expected.to_vec(), 2));

    let (seen, changes) = run(&mut app, move |mut inventories: InventoryMut| {
        assert_eq!(inventories.move_to((bag, 0), (rack, 1), 5), 0);
        assert!(!inventories.swap((bag, 0), (rack, 0)));
    });
    assert_eq!((seen, changes), (vec![], 0));

    let (seen, _) = run(&mut app, move |mut inventories: InventoryMut| {
        assert!(inventories.swap((bag, 3), (rack, 0)));
    });
    let expected = [(bag, Item::Sword, 0, 1), (rack, Item::Sword, 1, 0)];
    assert_eq!(seen, expected);
}

#[test]
fn several_steps_in_one_change_are_announced_as_one() {
    let (mut app, bag, _) = app();
    let (seen, changes) = run(&mut app, move |mut inventories: InventoryMut| {
        let left = inventories.change(bag, |inventory, defs| {
            assert_eq!(inventory.add(defs, Item::Sword, 1), 0);
            inventory.remove(&Item::Sword, 1);
            inventory.add(defs, Item::Potion, 100)
        });
        assert_eq!(left, Some(60));
    });
    assert_eq!((seen, changes), (vec![(bag, Item::Potion, 0, 40)], 1));
}

#[test]
fn what_does_nothing_is_no_change_and_has_no_message() {
    let (mut app, bag, rack) = app();
    let quiet = run(&mut app, move |mut inventories: InventoryMut| {
        assert_eq!(inventories.add(bag, Item::Undefined, 2), 2);
        assert_eq!(inventories.add(rack, Item::Potion, 2), 2);
        assert_eq!(inventories.remove(bag, &Item::Potion, 1), 0);
        assert_eq!(inventories.take(bag, 0, 1), None);
        assert_eq!(inventories.split(bag, 0, 1), None);
        assert!(inventories.swap((bag, 0), (bag, 1)));
        assert!(inventories.sort(bag));
        assert!(inventories.get(bag).unwrap().is_empty());
    });
    assert_eq!(quiet, (vec![], 0));
}

#[test]
fn nothing_happens_to_an_entity_that_is_gone_or_has_no_inventory() {
    let (mut app, bag, _) = app();
    let bare = app.world_mut().spawn_empty().id();
    let gone = app.world_mut().spawn(Inventory::new(1)).id();
    app.world_mut().despawn(gone);
    run(&mut app, move |mut inventories: InventoryMut| {
        assert_eq!(inventories.add(bag, Item::Gold, 5), 0);
    });

    let quiet = run(&mut app, move |mut inventories: InventoryMut| {
        for nobody in [bare, gone] {
            assert_eq!(inventories.add(nobody, Item::Gold, 2), 2);
            assert_eq!(inventories.remove(nobody, &Item::Gold, 1), 0);
            assert_eq!(inventories.take(nobody, 0, 1), None);
            assert_eq!(inventories.move_to((bag, 0), (nobody, 0), 5), 0);
            assert_eq!(inventories.move_to((nobody, 0), (bag, 0), 5), 0);
            assert_eq!(inventories.move_to((nobody, 0), (nobody, 1), 5), 0);
            assert!(!inventories.swap((bag, 0), (nobody, 0)));
            assert!(!inventories.swap((nobody, 0), (nobody, 1)));
            assert_eq!(inventories.split(nobody, 0, 1), None);
            assert!(!inventories.sort(nobody));
            assert_eq!(inventories.change(nobody, |_, _| ()), None);
            assert!(inventories.get(nobody).is_none());
        }
        assert_eq!(inventories.get(bag).unwrap().count(&Item::Gold), 5);
    });
    assert_eq!(quiet, (vec![], 0));
}

#[test]
fn a_message_outlives_its_entity() {
    let (mut app, bag, _) = app();
    let (seen, _) = run(
        &mut app,
        move |mut commands: Commands, mut inventories: InventoryMut| {
            assert_eq!(inventories.add(bag, Item::Gold, 5), 0);
            commands.entity(bag).despawn();
        },
    );
    assert_eq!(seen, [(bag, Item::Gold, 0, 5)]);
}

#[test]
fn an_inspector_can_see_the_slots_of_an_id_that_derives_reflect() {
    #[derive(bevy_reflect::Reflect, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Seen {
        Lamp,
    }

    let mut app = App::new();
    app.register_type::<ouranos_inventory::Inventory<Seen>>();
    let defs = ItemDefs::new([(Seen::Lamp, ItemDef::single())]).unwrap();
    let mut inventory = ouranos_inventory::Inventory::<Seen>::new(1);
    assert_eq!(inventory.add(&defs, Seen::Lamp, 1), 0);
    let inventory: &dyn bevy_reflect::PartialReflect = &inventory;
    assert!(format!("{inventory:?}").contains("Lamp"));
}
