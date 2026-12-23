//! Saving abilities, and reading their rules from a file.
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used)]

use ouranos_abilities::{
    AbilityDef, AbilityDefs, AbilityReportKind, Cooldown, HoldCost, HoldDef, Refusal, free,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Ability {
    Dash,
    Bow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Slot {
    First,
    Second,
}

type Abilities = ouranos_abilities::Abilities<Ability, Slot>;

fn defs(charges: u32) -> AbilityDefs<Ability> {
    let bow = AbilityDef::new().cooldown(1.0).hold(HoldDef::up_to(2.0));
    let dash = AbilityDef::new().cooldown(4.0).charges(charges);
    AbilityDefs::new([(Ability::Dash, dash), (Ability::Bow, bow)]).unwrap()
}

fn load(saved: &str) -> Abilities {
    serde_json::from_str(saved).unwrap()
}

#[test]
fn loading_restores_abilities_slots_charges_and_the_cooldown_in_progress() {
    let defs = defs(3);
    let mut abilities = Abilities::new([Ability::Bow, Ability::Dash]);
    let _ = abilities.equip(Slot::Second, &Ability::Dash);
    let _ = abilities.activate(&defs, &Ability::Dash, free);
    let _ = abilities.activate(&defs, &Ability::Dash, free);
    let _ = abilities.advance(&defs, 1.5);

    let mut loaded = load(&serde_json::to_string(&abilities).unwrap());

    assert_eq!(loaded, abilities);
    assert_eq!(loaded.charges(&defs, &Ability::Dash), 1);
    assert_eq!(*loaded.in_slot(&Slot::Second).unwrap().id(), Ability::Dash);
    assert!(loaded.in_slot(&Slot::First).is_none());
    let back = loaded.advance(&defs, 2.5);
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].kind, AbilityReportKind::Recharged { charges: 2 });
}

#[test]
fn a_hold_and_what_the_game_sets_from_elsewhere_are_not_saved() {
    let defs = defs(3);
    let mut abilities = Abilities::new([Ability::Bow]);
    let _ = abilities.activate(&defs, &Ability::Bow, free);
    let loaded = load(&serde_json::to_string(&abilities).unwrap());
    assert!(!loaded.is_holding());

    abilities.set_cooldown_factor(0.5);
    let _ = abilities.set_enabled(false);
    let mut loaded = load(&serde_json::to_string(&abilities).unwrap());
    assert_eq!(loaded, Abilities::new([Ability::Bow]));

    // Ready to go as it is.
    let _ = loaded.activate(&defs, &Ability::Bow, free);
    let _ = loaded.release(&defs, &Ability::Bow, free);
    assert_eq!(loaded.get(&Ability::Bow).unwrap().remaining(), 1.0);
}

#[test]
fn an_update_that_changes_the_charges_does_not_make_an_old_save_wrong() {
    let rested = load(&serde_json::to_string(&Abilities::new([Ability::Dash])).unwrap());
    assert_eq!(rested.charges(&defs(5), &Ability::Dash), 5);
    assert_eq!(rested.charges(&defs(2), &Ability::Dash), 2);

    let mut tired = Abilities::new([Ability::Dash]);
    for _ in 0..3 {
        let _ = tired.activate(&defs(3), &Ability::Dash, free);
    }
    let mut loaded = load(&serde_json::to_string(&tired).unwrap());
    let fewer = defs(1);
    assert_eq!(loaded.charges(&fewer, &Ability::Dash), 0);
    // One recharge is enough for the one charge there is now.
    assert_eq!(loaded.advance(&fewer, 4.0).len(), 1);
    assert_eq!(loaded.charges(&fewer, &Ability::Dash), 1);
}

#[test]
fn a_save_that_makes_no_sense_never_leaves_more_charges_than_there_are() {
    let defs = defs(3);
    let mut loaded = load(
        r#"{ "granted": [{
            "id": "Dash", "slot": null,
            "recharge": { "missing": 4000000000, "remaining": -1e300, "length": -5 }
        }] }"#,
    );
    let dash = loaded.get(&Ability::Dash).unwrap();
    assert!((0.0..=1.0).contains(&dash.fraction_left()));
    let answer = loaded.can_activate(&defs, &Ability::Dash);
    assert_eq!(answer, Err(Refusal::OnCooldown));

    assert_eq!(loaded.advance(&defs, 0.1).len(), 3);
    assert_eq!(
        loaded,
        load(
            r#"{ "granted": [{ "id": "Dash", "slot": null,
        "recharge": { "missing": 0, "remaining": 0, "length": 0 } }] }"#
        )
    );
    assert_eq!(loaded.charges(&defs, &Ability::Dash), 3);
}

#[test]
fn a_cooldown_on_its_own_is_saved_whole() {
    let mut cooldown = Cooldown::with_charges(86_400.0, 2);
    assert!(cooldown.try_use());
    cooldown.advance(400.0);
    let saved = serde_json::to_string(&cooldown).unwrap();
    assert_eq!(serde_json::from_str::<Cooldown>(&saved).unwrap(), cooldown);
}

#[test]
fn rules_can_be_read_from_a_file_and_are_checked() {
    let read = serde_json::from_str::<AbilityDefs<Ability>>;

    let defs = read(
        r#"{
            "Dash": { "cooldown": 4, "charges": 2 },
            "Bow": { "cost": 30, "hold": { "shortest": 0.2, "longest": 1.5, "pays": "Scaled" } }
        }"#,
    )
    .unwrap();
    let dash = AbilityDef::new().cooldown(4.0).charges(2);
    let bow = HoldDef::up_to(1.5).at_least(0.2).paid(HoldCost::Scaled);
    let bow = AbilityDef::new().cost(30.0).hold(bow);
    assert_eq!(defs.get(&Ability::Dash), Some(&dash));
    assert_eq!(defs.get(&Ability::Bow), Some(&bow));

    let error = read(r#"{ "Bow": { "hold": { "shortest": 2, "longest": 1 } } }"#).unwrap_err();
    let expected = "ability Bow can't be held for 2 to 1 seconds";
    assert!(error.to_string().contains(expected), "{error}");
    assert!(read(r#"{ "Bow": { "coldown": 1 } }"#).is_err());
    assert!(read(r#"{ "Bow": { "hold": { "longst": 1 } } }"#).is_err());
}
