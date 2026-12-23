//! What can be saved: every value comes back the same, or is refused while it is set.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use ouranos_saves::{SaveData, SaveError};
use serde::{Deserialize, Serialize};

mod common;
use common::{Folder, at};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Player {
    name: String,
    position: [f32; 2],
    target: Option<u32>,
}

fn player() -> Player {
    Player {
        name: "Ada \"the\nBrave\" \u{1F409}".to_owned(),
        position: [0.1, -7.25e-12],
        target: None,
    }
}

/// Through a file and back.
fn reloaded(data: &SaveData, test: &str) -> SaveData {
    let folder = Folder::new(test);
    let mut slots = folder.slots();
    slots.save("slot", data, &at("home")).unwrap();
    slots.load("slot").unwrap().data
}

fn is_refused<T: Serialize + for<'a> Deserialize<'a>>(value: &T) -> bool {
    let mut data = SaveData::default();
    data.set("key", &1).unwrap();
    let result = data.set("key", value);
    // Whatever was there stays.
    assert_eq!(data.get("key").unwrap(), result.is_err().then_some(1));
    matches!(result, Err(SaveError::Value { key, .. }) if key == "key")
}

#[test]
fn a_value_comes_back_as_it_was() {
    let mut data = SaveData::default();
    data.set("player", &player()).unwrap();
    data.set("flags", &vec![true, false]).unwrap();

    let loaded = reloaded(&data, "a_value_comes_back");

    assert_eq!(loaded, data);
    assert_eq!(loaded.get("player").unwrap(), Some(player()));
    assert_eq!(loaded.get("flags").unwrap(), Some(vec![true, false]));
    assert_eq!(loaded.get::<u32>("unheard of").unwrap(), None);
}

#[test]
fn entries_can_be_replaced_and_forgotten() {
    let mut data = SaveData::default();
    data.set("b", &1).unwrap();
    data.set("a", &2).unwrap();
    data.set("b", &3).unwrap();
    assert_eq!(data.keys().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(data.get("b").unwrap(), Some(3));

    assert!(data.remove("b"));
    assert!(!data.remove("b"));
    assert_eq!(data.get::<i32>("b").unwrap(), None);

    data.clear();
    assert_eq!(data, SaveData::default());
}

#[test]
fn data_is_equal_when_every_entry_is() {
    let one = |key: &str, value: i32| {
        let mut data = SaveData::default();
        data.set(key, &value).unwrap();
        data
    };
    assert_eq!(one("a", 1), one("a", 1));
    assert_ne!(one("a", 1), one("a", 2));
    assert_ne!(one("a", 1), one("b", 1));
    assert_ne!(one("a", 1), SaveData::default());
}

#[test]
fn a_value_of_another_type_is_an_error_that_names_its_key() {
    let mut data = SaveData::default();
    data.set("player", &"Ada".to_owned()).unwrap();
    let error = data.get::<Player>("player").unwrap_err().to_string();
    assert!(error.contains("\"player\""), "{error}");
}

#[test]
fn numbers_keep_every_bit() {
    // Without its feature `float_roundtrip`, `serde_json` reads some of these slightly wrong.
    let floats = [
        31.245_270_191_439_438,
        51.248_178_375_505_404,
        121.487_919_511_619_45,
        100.780_399_704_094_6,
        0.1 + 0.2,
        f64::MIN_POSITIVE,
        f64::MAX,
        -0.0,
    ];
    let singles = [0.1_f32, f32::MIN_POSITIVE, f32::MAX, 16_777_217.0];
    let mut data = SaveData::default();
    data.set("floats", &floats).unwrap();
    data.set("singles", &singles).unwrap();
    data.set("large", &u128::MAX).unwrap();
    data.set("small", &i128::MIN).unwrap();
    data.set("seed", &u64::MAX).unwrap();

    let loaded = reloaded(&data, "numbers_keep_every_bit");

    let bits = |floats: [f64; 8]| floats.map(f64::to_bits);
    let read: [f64; 8] = loaded.get("floats").unwrap().unwrap();
    assert_eq!(bits(read), bits(floats));
    let read: [f32; 4] = loaded.get("singles").unwrap().unwrap();
    assert_eq!(read.map(f32::to_bits), singles.map(f32::to_bits));
    assert_eq!(loaded.get("large").unwrap(), Some(u128::MAX));
    assert_eq!(loaded.get("small").unwrap(), Some(i128::MIN));
    assert_eq!(loaded.get("seed").unwrap(), Some(u64::MAX));
}

#[test]
fn nan_and_infinity_are_refused() {
    for number in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(is_refused(&number));
        assert!(is_refused(&f64::from(number)));
        assert!(is_refused(&Player {
            position: [0.0, number],
            ..player()
        }));
        assert!(is_refused(&Some([number, 0.0])));
    }
}

#[test]
fn an_option_of_nan_or_of_none_becomes_none() {
    let mut data = SaveData::default();
    data.set("nan", &Some(f32::NAN)).unwrap();
    data.set("some none", &Some(None::<u8>)).unwrap();
    assert_eq!(data.get::<Option<f32>>("nan").unwrap(), Some(None));
    assert_eq!(
        data.get::<Option<Option<u8>>>("some none").unwrap(),
        Some(None)
    );
}

#[test]
fn a_value_too_deep_to_be_read_again_is_refused() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Nested(Vec<Nested>);
    let nested = |depth| (1..depth).fold(Nested(vec![]), |inner, _| Nested(vec![inner]));

    let mut data = SaveData::default();
    data.set("deep", &nested(127)).unwrap();
    let loaded = reloaded(&data, "a_value_too_deep");
    assert_eq!(loaded.get("deep").unwrap(), Some(nested(127)));

    assert!(is_refused(&nested(128)));
}

#[test]
fn a_map_can_have_keys_that_are_one_plain_value() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    struct EnemyId(u32);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    enum Item {
        Rope,
        Potion(u8),
    }

    let enemies = BTreeMap::from([(EnemyId(7), 1.5), (EnemyId(12), 3.0)]);
    let items = BTreeMap::from([(Item::Rope, 2)]);
    let mut data = SaveData::default();
    data.set("enemies", &enemies).unwrap();
    data.set("items", &items).unwrap();

    let loaded = reloaded(&data, "a_map_can_have_keys");
    assert_eq!(loaded.get("enemies").unwrap(), Some(enemies));
    assert_eq!(loaded.get("items").unwrap(), Some(items));

    assert!(is_refused(&BTreeMap::from([((1, 2), "a tile".to_owned())])));
    assert!(is_refused(&BTreeMap::from([(Item::Potion(3), 1)])));
    // A list of pairs does the same.
    data.set("tiles", &vec![((1, 2), 5)]).unwrap();
    assert_eq!(data.get("tiles").unwrap(), Some(vec![((1, 2), 5)]));
}

#[test]
fn what_serde_itself_cannot_read_back_is_refused() {
    #[derive(Serialize, Deserialize)]
    struct Id {
        id: u128,
    }
    #[derive(Serialize, Deserialize)]
    struct Item {
        #[serde(flatten)]
        id: Id,
    }
    assert!(is_refused(&Item {
        id: Id { id: u128::MAX }
    }));
}
