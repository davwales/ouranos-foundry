//! Saving inventories, and reading the rules of items from a file.
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used)]

use ouranos_inventory::{Inventory, ItemDef, ItemDefs, SlotRule, Stack};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Item {
    Potion,
    Gem(u8),
}

/// Not serializable, because a rule is never saved.
#[derive(Clone, Debug, Default, PartialEq)]
struct Most(Option<u32>);

impl SlotRule<Item> for Most {
    fn most(&self, _: usize, _: &Item, _: &[Option<Stack<Item>>]) -> u32 {
        self.0.unwrap_or(u32::MAX)
    }
}

fn defs() -> ItemDefs<Item> {
    ItemDefs::new([
        (Item::Potion, ItemDef::stacks_to(5)),
        (Item::Gem(7), ItemDef::unlimited()),
    ])
    .unwrap()
}

#[test]
fn loading_restores_every_slot_but_not_the_rule() {
    let mut bag = Inventory::new(3).with_rule(Most(Some(3)));
    assert_eq!(bag.add(&defs(), Item::Potion, 2), 0);
    assert_eq!(bag.add(&defs(), Item::Gem(7), 3), 0);
    assert_eq!(bag.move_to(&defs(), 0, 2, 2), 2);

    let saved = serde_json::to_string(&bag).unwrap();
    assert!(!saved.contains("rule"), "{saved}");
    let loaded: Inventory<Item, Most> = serde_json::from_str(&saved).unwrap();

    assert_eq!(loaded.slots(), bag.slots());
    assert_eq!(loaded.rule(), &Most(None));
    assert_eq!(loaded.with_rule(Most(Some(3))), bag);
}

#[test]
fn a_growing_inventory_still_grows_when_it_is_loaded() {
    let mut store = Inventory::<Item>::growing();
    assert_eq!(store.add(&defs(), Item::Potion, 7), 0);
    let saved = serde_json::to_string(&store).unwrap();
    let mut loaded: Inventory<Item> = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, store);
    assert_eq!(loaded.add(&defs(), Item::Potion, 10), 0);
    assert_eq!(loaded.slots().len(), 4);
}

#[test]
fn an_edited_save_has_no_empty_stacks() {
    let read = |json: String| serde_json::from_str::<Inventory<Item>>(&json).unwrap();
    let nothing = r#"[{ "item": "Potion", "count": 0 }, null]"#;
    let fixed = read(format!(r#"{{ "slots": {nothing}, "grows": false }}"#));
    assert_eq!(fixed, Inventory::new(2));
    let growing = read(format!(r#"{{ "slots": {nothing}, "grows": true }}"#));
    assert_eq!(growing, Inventory::growing());
}

#[test]
fn an_edited_save_with_more_than_can_be_counted_does_no_harm() {
    let most = format!(r#"{{ "item": {{ "Gem": 7 }}, "count": {} }}"#, u32::MAX);
    let json = format!(r#"{{ "slots": [{most}, {most}, null], "grows": false }}"#);
    let mut bag: Inventory<Item> = serde_json::from_str(&json).unwrap();

    assert_eq!(bag.count(&Item::Gem(7)), u32::MAX);
    assert_eq!(bag.add(&defs(), Item::Gem(7), 1), 1);
    assert_eq!(bag.move_to(&defs(), 0, 1, 1), 0);
    assert!(!bag.sort(&defs()));
    assert_eq!(bag.remove(&Item::Gem(7), u32::MAX), u32::MAX);
    assert_eq!(bag.count(&Item::Gem(7)), u32::MAX);
}

#[test]
fn rules_can_be_read_from_a_file_and_are_checked() {
    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
    enum Item {
        Gold,
        Potion,
        Sword,
    }
    let read = serde_json::from_str::<ItemDefs<Item>>;

    let defs =
        read(r#"{ "Gold": { "stack": null }, "Potion": { "stack": 10 }, "Sword": {} }"#).unwrap();
    let listed: Vec<_> = defs.iter().map(|(_, def)| *def).collect();
    let expected = [
        ItemDef::unlimited(),
        ItemDef::stacks_to(10),
        ItemDef::single(),
    ];
    assert_eq!(listed, expected);

    let error = read(r#"{ "Sword": { "stack": 0 } }"#).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("item Sword can't have stacks of 0")
    );
    assert!(read(r#"{ "Sword": { "stak": 1 } }"#).is_err());
}
