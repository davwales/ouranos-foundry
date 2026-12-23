//! Reading tables from a file, and saving what dropped.
#![cfg(feature = "serde")]

use ouranos_loot::LootEntry::{Many, Nothing, One, Table};
use ouranos_loot::{Loot, LootTable};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Item {
    Gold,
    Potion,
    Crown,
}

#[test]
fn a_file_says_the_same_as_the_code() {
    let read: LootTable<Item> = serde_json::from_str(
        r#"{ "Chances": [
            [1, { "Many": ["Gold", { "start": 10, "end": 50 }] }],
            [0.25, { "Table": { "PickDistinct": [{ "start": 1, "end": 2 }, [
                [9, "Nothing"],
                [1, { "One": "Crown" }]
            ]] } }],
            [0.5, { "Table": { "Pick": [{ "start": 1, "end": 1 }, [[1, { "One": "Potion" }]]] } }]
        ] }"#,
    )
    .unwrap();

    let crowns = LootTable::pick_distinct(1..=2, [(9.0, Nothing), (1.0, One(Item::Crown))]);
    let potion = LootTable::pick(1..=1, [(1.0, One(Item::Potion))]);
    let written = LootTable::chances([
        (1.0, Many(Item::Gold, 10..=50)),
        (0.25, Table(crowns.unwrap())),
        (0.5, Table(potion.unwrap())),
    ]);
    assert_eq!(read, written.unwrap());
}

#[test]
fn a_table_is_checked_as_it_is_read_also_when_it_is_nested() {
    let error = |json| {
        let read = serde_json::from_str::<LootTable<Item>>(json);
        read.unwrap_err().to_string()
    };
    assert!(
        error(r#"{ "Chances": [[2, { "One": "Gold" }]] }"#).contains("a chance of 2 (entry 0)")
    );
    let nested = r#"{ "Chances": [[1, { "Table": { "Chances": [] } }]] }"#;
    assert!(error(nested).contains("needs an entry"));
}

#[test]
fn drops_can_be_saved() {
    let drops = vec![Loot {
        item: Item::Gold,
        quantity: 12,
    }];
    let saved = serde_json::to_string(&drops).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<Loot<Item>>>(&saved).unwrap(),
        drops
    );
}
