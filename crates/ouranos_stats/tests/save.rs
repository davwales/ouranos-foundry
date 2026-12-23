//! Saving stats, and reading definitions and modifiers from a file.
#![cfg(feature = "serde")]

use ouranos_stats::{Modifier, StatDef, StatDefs};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Stat {
    MaxHealth,
    Speed,
    Resist(Element),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Element {
    Fire,
}

/// Not saved, so it needs no `serde`.
#[derive(Clone, Debug, PartialEq)]
struct Slot(u8);

type Stats = ouranos_stats::Stats<Stat, Slot>;

#[test]
fn saving_keeps_the_bases_of_its_own_and_no_modifiers() {
    let mut stats = Stats::new([(Stat::MaxHealth, 140.0)]);
    stats.set_modifiers(Slot(1), [Modifier::add(Stat::MaxHealth, 50.0)]);

    let saved = serde_json::to_string(&stats).unwrap();
    assert_eq!(saved, r#"[["MaxHealth",140.0]]"#);
    let loaded: Stats = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, Stats::new([(Stat::MaxHealth, 140.0)]));

    // The speed was never set, so it follows its definition, also when that changed since.
    let defs = StatDefs::new([(Stat::Speed, StatDef::new(6.0))]).unwrap();
    assert_eq!(loaded.value(&defs, &Stat::Speed), 6.0);
}

#[test]
fn an_id_that_holds_data_can_be_saved() {
    let stats = Stats::new([(Stat::Resist(Element::Fire), 0.25)]);
    let saved = serde_json::to_string(&stats).unwrap();
    assert_eq!(serde_json::from_str::<Stats>(&saved).unwrap(), stats);
}

#[test]
fn definitions_can_be_read_from_a_file_and_are_checked() {
    let read = serde_json::from_str::<StatDefs<Stat>>;

    let defs = read(r#"{ "MaxHealth": { "base": 100, "min": 1 }, "Speed": { "base": 5 } }"#);
    let defs = defs.unwrap();
    let max_health = StatDef::new(100.0).min(1.0);
    assert_eq!(defs.get(&Stat::MaxHealth), Some(&max_health));
    assert_eq!(defs.get(&Stat::Speed), Some(&StatDef::new(5.0)));

    let error = read(r#"{ "Speed": { "min": 2, "max": 1 } }"#).unwrap_err();
    let expected = "stat Speed can't be at least 2 and at most 1";
    assert!(error.to_string().contains(expected), "{error}");
    assert!(read(r#"{ "Speed": { "bse": 5 } }"#).is_err());
}

#[test]
fn the_modifiers_of_an_item_can_be_read_from_a_file() {
    let read = serde_json::from_str::<Vec<Modifier<Stat>>>;

    let modifiers = read(
        r#"[
            { "stat": "MaxHealth", "change": { "Add": 50 } },
            { "stat": "Speed", "change": { "Percent": -0.1 } },
            { "stat": "Speed", "change": { "Multiply": 2 } },
            { "stat": "Speed", "change": { "Override": { "value": 0 } } }
        ]"#,
    )
    .unwrap();

    let expected = [
        Modifier::add(Stat::MaxHealth, 50.0),
        Modifier::percent(Stat::Speed, -0.1),
        Modifier::multiply(Stat::Speed, 2.0),
        Modifier::override_to(Stat::Speed, 0.0, 0),
    ];
    assert_eq!(modifiers, expected);
    let saved = serde_json::to_string(&modifiers).unwrap();
    assert_eq!(read(&saved).unwrap(), expected);
}
