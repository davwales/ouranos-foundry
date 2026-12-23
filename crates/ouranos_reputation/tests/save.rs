//! Saving reputation, and loading it into a game whose rules are not the same any more.
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used)]

use ouranos_reputation::{ReputationDefs, ScopeDef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Scope {
    Vale,
    Town(u32),
}

type Reputation = ouranos_reputation::Reputation<Scope>;

fn defs(factor: f32, base: f32) -> ReputationDefs<Scope> {
    let vale = ScopeDef::top().base(base);
    let town = ScopeDef::under(Scope::Vale).factor(factor);
    ReputationDefs::new([(Scope::Vale, vale), (Scope::Town(7), town)]).unwrap()
}

fn save_and_load(reputation: &Reputation) -> Reputation {
    let saved = serde_json::to_string(reputation).unwrap();
    serde_json::from_str(&saved).unwrap()
}

#[test]
fn loading_restores_every_standing_and_pin() {
    let defs = defs(0.5, 0.0);
    let mut reputation = Reputation::default();
    let _ = reputation.change(&defs, Scope::Town(7), 8.0);
    let _ = reputation.pin(&defs, Scope::Town(7), 30.0);

    let mut loaded = save_and_load(&reputation);

    assert_eq!(loaded, reputation);
    assert_eq!(loaded.standing(&defs, &Scope::Vale), 4.0);
    assert_eq!(loaded.pinned(&Scope::Town(7)), Some(30.0));
    let unpinned = loaded.unpin(&defs, &Scope::Town(7)).unwrap();
    assert_eq!((unpinned.before, unpinned.after), (30.0, 8.0));
}

#[test]
fn new_rules_apply_to_an_old_save() {
    let mut reputation = Reputation::default();
    let _ = reputation.change(&defs(0.5, 0.0), Scope::Town(7), 8.0);

    let loaded = save_and_load(&reputation);

    let defs = defs(0.25, 100.0);
    assert_eq!(loaded.standing(&defs, &Scope::Vale), 102.0);
    assert_eq!(loaded.standing(&defs, &Scope::Town(7)), 33.0);
}

#[test]
fn what_is_saved_for_a_scope_without_rules_waits_until_it_has_them() {
    let mut reputation = Reputation::default();
    let _ = reputation.change(&defs(0.5, 0.0), Scope::Town(7), 8.0);
    let _ = reputation.pin(&defs(0.5, 0.0), Scope::Town(7), 30.0);

    let loaded = save_and_load(&reputation);
    let mut defs = ReputationDefs::new([(Scope::Vale, ScopeDef::top())]).unwrap();
    assert_eq!(loaded.standing(&defs, &Scope::Vale), 0.0);
    assert_eq!(loaded.standing(&defs, &Scope::Town(7)), 0.0);

    let town = ScopeDef::under(Scope::Vale);
    defs.add(Scope::Town(7), town).unwrap();
    assert_eq!(loaded.standing(&defs, &Scope::Vale), 4.0);
    assert_eq!(loaded.standing(&defs, &Scope::Town(7)), 30.0);
}
