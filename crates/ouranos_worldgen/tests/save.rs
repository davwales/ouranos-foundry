//! Saving a plan, and reading its rules from a file.
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used)]

use glam::IVec2;
use ouranos_worldgen::{BiomeRules, WorldRules};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Biome {
    Forest,
    Desert,
}

type WorldPlan = ouranos_worldgen::WorldPlan<Biome>;

fn plan() -> WorldPlan {
    let rules = WorldRules {
        biomes: vec![
            BiomeRules::new(Biome::Forest),
            BiomeRules::new(Biome::Desert),
        ],
        ..WorldRules::default()
    };
    WorldPlan::new(6, &rules).unwrap()
}

#[test]
fn a_loaded_plan_answers_like_the_one_that_was_saved() {
    let plan = plan();
    let saved = serde_json::to_string(&plan).unwrap();
    let loaded: WorldPlan = serde_json::from_str(&saved).unwrap();

    assert_eq!(loaded, plan);
    assert_eq!(serde_json::to_string(&loaded).unwrap(), saved);
    for tile in (0..10_000).map(|i| IVec2::new(i % 100, i / 100) * 10) {
        assert_eq!(loaded.biome_at(tile), plan.biome_at(tile));
        assert_eq!(loaded.town_at(tile), plan.town_at(tile));
        assert_eq!(loaded.road_at(tile, 4), plan.road_at(tile, 4));
    }
}

#[test]
fn a_damaged_plan_is_an_error() {
    let saved = serde_json::to_value(plan()).unwrap();
    let read = |saved: Value| serde_json::from_value::<WorldPlan>(saved);
    assert!(read(saved.clone()).is_ok());

    for (field, value) in [
        ("/size", json!(0)),
        ("/size", json!(-1000)),
        ("/size", json!(i32::MAX)),
        ("/size", json!(50)),
        ("/regions", json!([])),
        ("/regions/0/center", json!([-1, 5])),
        ("/regions/0/biome", json!("Tundra")),
        ("/towns/0/at", json!([5, 1000])),
        ("/towns/0/radius", json!(-1)),
        ("/towns/0/radius", json!(i32::MAX)),
        ("/towns/0/region", json!(8)),
        ("/towns", json!([])),
        ("/roads/0/from", json!(1_000_000)),
        ("/roads/0/to", json!(1_000_000)),
        ("/roads/0/path", json!([])),
        ("/roads/0/path/0", json!([0, 0])),
        ("/roads/0/path/1", json!([i32::MIN, 0])),
        ("/roads", json!(null)),
    ] {
        let mut damaged = saved.clone();
        *damaged.pointer_mut(field).unwrap() = value.clone();
        assert!(read(damaged).is_err(), "{field} can be {value}");
    }
}

#[test]
fn rules_can_be_read_from_a_file() {
    let read = serde_json::from_str::<WorldRules<Biome>>;

    let rules = read(
        r#"{
            "regions": 3,
            "biomes": [{ "biome": "Desert", "weight": 1, "towns": { "start": 0, "end": 2 } }]
        }"#,
    )
    .unwrap();
    let expected = WorldRules {
        regions: 3,
        biomes: vec![BiomeRules {
            towns: 0..=2,
            ..BiomeRules::new(Biome::Desert)
        }],
        ..WorldRules::default()
    };
    assert_eq!(rules, expected);
    assert!(read(r#"{ "region": 3 }"#).is_err());
}
