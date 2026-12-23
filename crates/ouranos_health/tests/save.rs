//! Saving health, and loading what can't be trusted.
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used)]

use ouranos_health::Health;
use serde::Deserialize;
use serde::de::value::{Error, MapDeserializer};

/// JSON has no way to write NaN. Other formats do.
fn load(current: f32, max: f32) -> Health {
    let fields = [("current", current), ("max", max)];
    Health::deserialize(MapDeserializer::<_, Error>::new(fields.into_iter())).unwrap()
}

#[test]
fn loading_restores_the_current_health_and_the_maximum() {
    let mut health = Health::new(150.0);
    health.damage(30.0);

    let saved = serde_json::to_string(&health).unwrap();
    assert_eq!(saved, r#"{"current":120.0,"max":150.0}"#);
    assert_eq!(serde_json::from_str::<Health>(&saved).unwrap(), health);

    health.kill();
    let saved = serde_json::to_string(&health).unwrap();
    assert!(serde_json::from_str::<Health>(&saved).unwrap().is_dead());
}

#[test]
fn invulnerability_is_not_saved() {
    let mut health = Health::new(10.0);
    health.set_invulnerable(true);
    let saved = serde_json::to_string(&health).unwrap();
    let loaded: Health = serde_json::from_str(&saved).unwrap();
    assert!(!loaded.is_invulnerable());
}

#[test]
fn a_broken_save_gives_health_that_makes_sense() {
    assert_eq!(load(150.0, 100.0), Health::new(100.0));
    assert_eq!(load(f32::NAN, 100.0), Health::new(100.0));
    assert_eq!(load(50.0, f32::NAN), Health::new(1.0));
    assert_eq!(load(50.0, -3.0), Health::new(1.0));
    assert!(load(-5.0, 100.0).is_dead());
    assert!(load(f32::INFINITY, f32::INFINITY).fraction() == 1.0);
    assert!(serde_json::from_str::<Health>(r#"{"current":null,"max":100.0}"#).is_err());
}
