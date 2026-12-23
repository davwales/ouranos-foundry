//! The rules of abilities: using, holding, paying, slots, and the order of reports.
#![allow(clippy::unwrap_used, clippy::panic)]

use ouranos_abilities::AbilityReportKind::{
    Activated, Equipped, Granted, HoldCancelled, HoldStarted, Recharged, Revoked, Unequipped,
};
use ouranos_abilities::{
    AbilityDef, AbilityDefs, AbilityReport, AbilityReportKind, BadAbility, HoldCost, HoldDef,
    Refusal, free,
};

type Abilities = ouranos_abilities::Abilities<&'static str, u8>;
type Defs = AbilityDefs<&'static str>;

const FULL: AbilityReportKind = Activated { power: 1.0 };

fn defs() -> Defs {
    let held = |cost, hold| AbilityDef::new().cooldown(3.0).cost(cost).hold(hold);
    AbilityDefs::new([
        ("jump", AbilityDef::new()),
        ("bolt", AbilityDef::new().cooldown(4.0).cost(10.0)),
        ("dash", AbilityDef::new().cooldown(2.0).charges(3)),
        ("bow", held(40.0, HoldDef::up_to(2.0).at_least(0.5))),
        (
            "orb",
            held(40.0, HoldDef::up_to(2.0).paid(HoldCost::Scaled)),
        ),
        (
            "beam",
            held(10.0, HoldDef::endless().paid(HoldCost::Drained)),
        ),
        (
            "ray",
            held(
                10.0,
                HoldDef::up_to(4.0).at_least(1.0).paid(HoldCost::Drained),
            ),
        ),
    ])
    .unwrap()
}

fn all(defs: &Defs) -> Abilities {
    Abilities::new(defs.iter().map(|(id, _)| *id))
}

/// A pool that pays all or nothing, and remembers what it was asked for.
struct Pool {
    left: f32,
    asked: Vec<f32>,
}

impl Pool {
    fn new(left: f32) -> Self {
        Self {
            left,
            asked: Vec::new(),
        }
    }

    fn pay(&mut self, cost: f32) -> bool {
        self.asked.push(cost);
        let can_pay = self.left >= cost;
        if can_pay {
            self.left -= cost;
        }
        can_pay
    }
}

fn never(cost: f32) -> bool {
    panic!("asked to pay {cost}")
}

fn seen(
    reports: impl IntoIterator<Item = AbilityReport<&'static str>>,
) -> Vec<(&'static str, AbilityReportKind)> {
    reports.into_iter().map(|r| (r.id, r.kind)).collect()
}

/// Starts to hold it and keeps holding for this long.
fn hold(abilities: &mut Abilities, defs: &Defs, id: &'static str, seconds: f64) {
    let started = abilities.activate(defs, &id, never).unwrap();
    assert_eq!((started.id, started.kind), (id, HoldStarted));
    assert_eq!(abilities.advance(defs, seconds), []);
}

// ---- Having abilities ----

#[test]
fn granting_adds_an_ability_with_all_its_charges_and_only_once() {
    let defs = defs();
    let mut abilities = Abilities::default();

    assert_eq!(seen(abilities.grant(&defs, "dash")), [("dash", Granted)]);
    assert_eq!(abilities.charges(&defs, &"dash"), 3);

    let _ = abilities.activate(&defs, &"dash", free);
    assert_eq!(abilities.grant(&defs, "dash"), None);
    assert_eq!(abilities.charges(&defs, &"dash"), 2);
    assert_eq!(abilities.iter().count(), 1);
}

#[test]
fn an_ability_without_rules_is_not_granted_and_never_activated() {
    let defs = defs();
    let mut abilities = Abilities::default();
    assert_eq!(abilities.grant(&defs, "unheard of"), None);
    assert!(abilities.get(&"unheard of").is_none());

    let mut abilities = Abilities::new(["unheard of"]);
    let answer = abilities.activate(&defs, &"unheard of", never);
    assert_eq!(answer, Err(Refusal::Unknown));
    assert_eq!(abilities.advance(&defs, 1.0), []);
}

#[test]
fn revoking_forgets_the_cooldown_and_the_slot() {
    let defs = defs();
    let mut abilities = all(&defs);
    let _ = abilities.equip(1, &"bolt");
    let _ = abilities.activate(&defs, &"bolt", free);

    assert_eq!(seen(abilities.revoke(&"bolt")), [("bolt", Revoked)]);
    assert_eq!(abilities.revoke(&"bolt"), []);
    assert!(abilities.in_slot(&1).is_none());

    let _ = abilities.grant(&defs, "bolt");
    assert_eq!(abilities.charges(&defs, &"bolt"), 1);
    assert_eq!(abilities.get(&"bolt").unwrap().slot(), None);
}

// ---- Using them ----

#[test]
fn activating_pays_once_and_starts_the_cooldown() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(15.0);

    let used = abilities.activate(&defs, &"bolt", |cost| mana.pay(cost));

    assert_eq!(seen(used), [("bolt", FULL)]);
    assert_eq!(mana.asked, [10.0]);
    assert_eq!(abilities.charges(&defs, &"bolt"), 0);
    let bolt = abilities.get(&"bolt").unwrap();
    assert_eq!((bolt.remaining(), bolt.fraction_left()), (4.0, 1.0));
}

#[test]
fn a_refusal_changes_nothing_and_asks_for_no_payment() {
    let defs = defs();
    let mut abilities = Abilities::new(["bolt", "bow"]);
    let _ = abilities.activate(&defs, &"bolt", free);
    let _ = abilities.activate(&defs, &"bow", never);
    let before = abilities.clone();

    for (id, refusal) in [
        ("dash", Refusal::Unknown),
        ("bolt", Refusal::OnCooldown),
        ("bow", Refusal::Held),
    ] {
        assert_eq!(abilities.activate(&defs, &id, never), Err(refusal));
        assert_eq!(abilities.can_activate(&defs, &id), Err(refusal));
    }
    assert_eq!(abilities, before);
}

#[test]
fn what_cannot_be_paid_for_is_refused_last_and_keeps_its_charge() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(5.0);

    assert_eq!(abilities.can_activate(&defs, &"bolt"), Ok(()));
    let answer = abilities.activate(&defs, &"bolt", |cost| mana.pay(cost));

    assert_eq!(answer, Err(Refusal::CantPay));
    assert_eq!(mana.asked, [10.0]);
    assert_eq!(abilities, all(&defs));
}

#[test]
fn an_ability_without_a_cost_never_asks_for_payment() {
    let defs = defs();
    let mut abilities = all(&defs);
    assert!(abilities.activate(&defs, &"dash", never).is_ok());
}

#[test]
fn without_a_cooldown_it_is_always_ready_and_nothing_comes_back() {
    let defs = defs();
    let mut abilities = all(&defs);
    for _ in 0..5 {
        assert!(abilities.activate(&defs, &"jump", free).is_ok());
    }
    assert_eq!(abilities.charges(&defs, &"jump"), 1);
    assert_eq!(abilities.advance(&defs, 1.0), []);
}

#[test]
fn every_charge_that_comes_back_is_reported_with_how_many_there_are() {
    let defs = defs();
    let mut abilities = all(&defs);
    for _ in 0..3 {
        let _ = abilities.activate(&defs, &"dash", free);
    }

    let restored = abilities.advance(&defs, 5.0);

    assert_eq!(
        seen(restored),
        [
            ("dash", Recharged { charges: 1 }),
            ("dash", Recharged { charges: 2 }),
        ]
    );
    assert_eq!(abilities.get(&"dash").unwrap().remaining(), 1.0);
    let last = abilities.advance(&defs, 1.0);
    assert_eq!(seen(last), [("dash", Recharged { charges: 3 })]);
}

#[test]
fn abilities_report_in_the_order_they_were_granted() {
    let defs = defs();
    let mut abilities = Abilities::new(["dash", "bolt"]);
    // Used the other way round.
    let _ = abilities.activate(&defs, &"bolt", free);
    let _ = abilities.activate(&defs, &"dash", free);

    assert_eq!(
        seen(abilities.advance(&defs, 4.0)),
        [
            ("dash", Recharged { charges: 3 }),
            ("bolt", Recharged { charges: 1 }),
        ]
    );
}

#[test]
fn a_cooldown_factor_counts_from_the_next_charge_on() {
    let defs = AbilityDefs::new([("dash", AbilityDef::new().cooldown(4.0).charges(3))]).unwrap();
    let mut abilities = all(&defs);
    for _ in 0..3 {
        let _ = abilities.activate(&defs, &"dash", free);
    }
    let _ = abilities.advance(&defs, 1.0);
    abilities.set_cooldown_factor(0.5);
    abilities.set_cooldown_factor(f64::NAN);
    abilities.set_cooldown_factor(-1.0);

    assert_eq!(abilities.advance(&defs, 0.5), []);
    assert_eq!(abilities.get(&"dash").unwrap().fraction_left(), 0.625);
    assert_eq!(abilities.advance(&defs, 3.0).len(), 1);
    let dash = abilities.get(&"dash").unwrap();
    assert_eq!((dash.remaining(), dash.fraction_left()), (1.5, 0.75));

    // And for one that is used from now on.
    let mut abilities = all(&defs);
    abilities.set_cooldown_factor(0.5);
    let _ = abilities.activate(&defs, &"dash", free);
    assert_eq!(abilities.get(&"dash").unwrap().remaining(), 2.0);
}

#[test]
fn time_that_makes_no_sense_changes_nothing() {
    let defs = defs();
    let mut abilities = all(&defs);
    let _ = abilities.activate(&defs, &"bolt", free);
    hold(&mut abilities, &defs, "bow", 1.0);
    let before = abilities.clone();

    for dt in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(abilities.advance(&defs, dt), []);
    }
    assert_eq!(abilities, before);
}

// ---- Holding them ----

#[test]
fn a_hold_grows_in_power_and_is_used_when_it_is_let_go() {
    let defs = defs();
    let mut abilities = all(&defs);
    hold(&mut abilities, &defs, "bow", 1.5);
    assert_eq!(abilities.get(&"bow").unwrap().power(), Some(0.75));
    assert_eq!(abilities.charges(&defs, &"bow"), 1);

    let released = abilities.release(&defs, &"bow", free);

    assert_eq!(seen(released), [("bow", Activated { power: 0.75 })]);
    assert_eq!(abilities.get(&"bow").unwrap().power(), None);
    assert_eq!(abilities.charges(&defs, &"bow"), 0);
    assert_eq!(abilities.release(&defs, &"bow", never), None);
}

#[test]
fn power_adds_up_over_uneven_steps_and_stops_at_1() {
    let hold = HoldDef::up_to(1.5).paid(HoldCost::Scaled);
    let defs = AbilityDefs::new([("orb", AbilityDef::new().cost(40.0).hold(hold))]).unwrap();
    for (steps, power, cost) in [
        (1, 0.066_666_67, 2.666_666_7),
        (2, 0.3, 12.0),
        (3, 0.433_333_34, 17.333_334),
        (4, 0.833_333_3, 33.333_332),
        (5, 1.0, 40.0),
    ] {
        let mut abilities = all(&defs);
        let mut mana = Pool::new(100.0);
        let _ = abilities.activate(&defs, &"orb", never);
        for dt in [0.1, 0.35, 0.2, 0.6, 0.6].into_iter().take(steps) {
            let _ = abilities.advance(&defs, dt);
        }
        let released = abilities.release(&defs, &"orb", |cost| mana.pay(cost));
        assert_eq!(seen(released), [("orb", Activated { power })]);
        assert_eq!(mana.asked, [cost]);
    }
}

#[test]
fn a_hold_shorter_than_its_shortest_is_cancelled_for_free() {
    let defs = defs();
    let mut abilities = all(&defs);
    hold(&mut abilities, &defs, "bow", 0.4);
    let released = abilities.release(&defs, &"bow", never);
    assert_eq!(seen(released), [("bow", HoldCancelled)]);
    assert_eq!(abilities.charges(&defs, &"bow"), 1);

    hold(&mut abilities, &defs, "bow", 0.5);
    let released = abilities.release(&defs, &"bow", free);
    assert_eq!(seen(released), [("bow", Activated { power: 0.25 })]);
}

#[test]
fn a_fixed_hold_pays_its_whole_cost_when_it_is_let_go() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(100.0);
    hold(&mut abilities, &defs, "bow", 0.5);
    let _ = abilities.release(&defs, &"bow", |cost| mana.pay(cost));
    assert_eq!(mana.asked, [40.0]);
}

#[test]
fn a_hold_that_cannot_be_paid_for_is_cancelled() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(5.0);
    hold(&mut abilities, &defs, "orb", 0.5);

    let released = abilities.release(&defs, &"orb", |cost| mana.pay(cost));

    assert_eq!(mana.asked, [10.0]);
    assert_eq!(seen(released), [("orb", HoldCancelled)]);
    assert!(!abilities.is_holding());
    assert_eq!(abilities.charges(&defs, &"orb"), 1);
}

#[test]
fn a_drained_hold_is_paid_by_the_second_and_not_again_when_it_is_let_go() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(100.0);
    let _ = abilities.activate(&defs, &"beam", never);

    for dt in [0.5, 2.0] {
        let _ = abilities.advance(&defs, dt);
        let ended = abilities.pay_holds(&defs, |ability, cost| {
            assert_eq!((*ability.id(), ability.power()), ("beam", Some(1.0)));
            mana.pay(cost)
        });
        assert_eq!(ended, []);
    }
    // Nothing is due twice.
    assert_eq!(abilities.pay_holds(&defs, |_, cost| never(cost)), []);

    let released = abilities.release(&defs, &"beam", never);
    assert_eq!(seen(released), [("beam", FULL)]);
    assert_eq!(mana.asked, [5.0, 20.0]);
    assert_eq!(abilities.charges(&defs, &"beam"), 0);
}

#[test]
fn a_drained_hold_that_runs_dry_is_let_go_with_the_power_that_was_paid_for() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(25.0);
    let _ = abilities.activate(&defs, &"ray", never);

    let mut ended = Vec::new();
    for _ in 0..3 {
        assert_eq!(abilities.advance(&defs, 1.0), []);
        ended.extend(seen(abilities.pay_holds(&defs, |_, cost| mana.pay(cost))));
    }

    assert_eq!(ended, [("ray", Activated { power: 0.5 })]);
    assert_eq!(mana.left, 5.0);
    assert!(!abilities.is_holding());
}

#[test]
fn a_drained_hold_that_was_never_paid_for_or_not_long_enough_is_cancelled() {
    let defs = defs();
    for (id, left) in [("beam", 0.0), ("ray", 5.0)] {
        let mut abilities = all(&defs);
        let mut mana = Pool::new(left);
        let _ = abilities.activate(&defs, &id, never);
        let mut ended = Vec::new();
        for _ in 0..3 {
            let _ = abilities.advance(&defs, 0.5);
            ended.extend(seen(abilities.pay_holds(&defs, |_, cost| mana.pay(cost))));
        }
        assert_eq!(ended, [(id, HoldCancelled)]);
        assert_eq!(abilities.charges(&defs, &id), 1);
    }

    // Let go before any time passed: that would be for free too.
    let mut abilities = all(&defs);
    let _ = abilities.activate(&defs, &"beam", never);
    let released = abilities.release(&defs, &"beam", never);
    assert_eq!(seen(released), [("beam", HoldCancelled)]);
}

#[test]
fn what_a_drained_hold_still_owes_is_due_when_it_is_let_go() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(15.0);
    let _ = abilities.activate(&defs, &"ray", never);
    let _ = abilities.advance(&defs, 1.0);
    let _ = abilities.pay_holds(&defs, |_, cost| mana.pay(cost));
    let _ = abilities.advance(&defs, 1.0);

    let released = abilities.release(&defs, &"ray", |cost| mana.pay(cost));

    assert_eq!(mana.asked, [10.0, 10.0]);
    // It could pay for the first second only.
    assert_eq!(seen(released), [("ray", Activated { power: 0.25 })]);
}

#[test]
fn a_game_can_stop_a_drained_hold_from_costing_at_full_power() {
    let defs = defs();
    let mut abilities = all(&defs);
    let mut mana = Pool::new(100.0);
    let _ = abilities.activate(&defs, &"ray", never);
    for _ in 0..10 {
        let _ = abilities.advance(&defs, 1.0);
        let _ = abilities.pay_holds(&defs, |ability, cost| {
            ability.power() == Some(1.0) || mana.pay(cost)
        });
    }
    assert_eq!(mana.asked, [10.0; 3]);
    assert_eq!(abilities.get(&"ray").unwrap().power(), Some(1.0));
}

#[test]
fn cancelling_ends_a_hold_without_using_or_paying() {
    let defs = defs();
    let mut abilities = all(&defs);
    hold(&mut abilities, &defs, "bow", 1.0);

    assert_eq!(seen(abilities.cancel(&"bow")), [("bow", HoldCancelled)]);
    assert_eq!(abilities.cancel(&"bow"), None);
    assert_eq!(abilities.charges(&defs, &"bow"), 1);
}

#[test]
fn every_hold_can_be_cancelled_in_one_call() {
    let defs = defs();
    let mut abilities = all(&defs);
    hold(&mut abilities, &defs, "orb", 1.0);
    hold(&mut abilities, &defs, "bow", 1.0);
    assert!(abilities.is_holding());

    assert_eq!(
        seen(abilities.cancel_all()),
        [("bow", HoldCancelled), ("orb", HoldCancelled)]
    );
    assert!(!abilities.is_holding());
}

#[test]
fn an_ability_with_charges_can_be_held_again_while_one_comes_back() {
    let def = AbilityDef::new().cooldown(2.0).charges(2);
    let defs = AbilityDefs::new([("bow", def.hold(HoldDef::up_to(4.0)))]).unwrap();
    let mut abilities = all(&defs);
    hold(&mut abilities, &defs, "bow", 1.0);
    let _ = abilities.release(&defs, &"bow", free);
    let _ = abilities.activate(&defs, &"bow", free);

    let restored = abilities.advance(&defs, 2.0);

    assert_eq!(seen(restored), [("bow", Recharged { charges: 2 })]);
    assert_eq!(abilities.get(&"bow").unwrap().power(), Some(0.5));
}

#[test]
fn disabling_cancels_every_hold_and_refuses_while_cooldowns_run_on() {
    let defs = defs();
    let mut abilities = all(&defs);
    let _ = abilities.activate(&defs, &"bolt", free);
    hold(&mut abilities, &defs, "beam", 1.0);

    let stunned = abilities.set_enabled(false);

    assert_eq!(seen(stunned), [("beam", HoldCancelled)]);
    assert_eq!(abilities.set_enabled(false), []);
    let answer = abilities.activate(&defs, &"bolt", never);
    assert_eq!(answer, Err(Refusal::Disabled));
    assert_eq!(abilities.can_activate(&defs, &"dash"), answer.map(|_| ()));

    let restored = abilities.advance(&defs, 3.0);
    assert_eq!(seen(restored), [("bolt", Recharged { charges: 1 })]);
    assert_eq!(abilities.pay_holds(&defs, |_, cost| never(cost)), []);

    assert_eq!(abilities.set_enabled(true), []);
    assert_eq!(abilities.can_activate(&defs, &"bolt"), Ok(()));
}

#[test]
fn revoking_cancels_the_hold_first() {
    let defs = defs();
    let mut abilities = all(&defs);
    hold(&mut abilities, &defs, "bow", 1.0);
    assert_eq!(
        seen(abilities.revoke(&"bow")),
        [("bow", HoldCancelled), ("bow", Revoked)]
    );
}

#[test]
fn a_hold_whose_rules_are_gone_is_cancelled_when_it_is_let_go() {
    let defs = defs();
    let mut abilities = all(&defs);
    hold(&mut abilities, &defs, "bow", 1.0);
    let without = AbilityDefs::new([("jump", AbilityDef::new())]).unwrap();
    assert_eq!(abilities.advance(&without, 1.0), []);
    let released = abilities.release(&without, &"bow", never);
    assert_eq!(seen(released), [("bow", HoldCancelled)]);
}

// ---- Slots ----

#[test]
fn an_ability_sits_in_one_slot_and_a_slot_holds_one_ability() {
    let defs = defs();
    let mut abilities = all(&defs);
    let in_slot = |abilities: &Abilities, slot| abilities.in_slot(&slot).map(|a| *a.id());

    assert_eq!(seen(abilities.equip(1, &"bolt")), [("bolt", Equipped)]);
    assert_eq!(abilities.equip(1, &"bolt"), []);
    assert_eq!(abilities.equip(1, &"unheard of"), []);
    assert_eq!(in_slot(&abilities, 1), Some("bolt"));

    // It moves, and leaves its old slot empty.
    assert_eq!(seen(abilities.equip(2, &"bolt")), [("bolt", Equipped)]);
    assert_eq!(in_slot(&abilities, 1), None);

    // Another takes its place.
    assert_eq!(
        seen(abilities.equip(2, &"dash")),
        [("bolt", Unequipped), ("dash", Equipped)]
    );
    assert_eq!(in_slot(&abilities, 2), Some("dash"));
    assert_eq!(abilities.get(&"bolt").unwrap().slot(), None);

    assert_eq!(seen(abilities.unequip(&2)), [("dash", Unequipped)]);
    assert_eq!(abilities.unequip(&2), []);
    assert_eq!(in_slot(&abilities, 2), None);
}

#[test]
fn swapping_exchanges_two_slots_of_which_one_may_be_empty() {
    let defs = defs();
    let mut abilities = all(&defs);
    let _ = abilities.equip(1, &"bolt");
    let _ = abilities.equip(2, &"dash");

    assert_eq!(
        seen(abilities.swap(&1, &2)),
        [("bolt", Equipped), ("dash", Equipped)]
    );
    assert_eq!(*abilities.in_slot(&1).unwrap().id(), "dash");
    assert_eq!(*abilities.in_slot(&2).unwrap().id(), "bolt");

    assert_eq!(seen(abilities.swap(&1, &3)), [("dash", Equipped)]);
    assert!(abilities.in_slot(&1).is_none());
    assert_eq!(*abilities.in_slot(&3).unwrap().id(), "dash");

    assert_eq!(abilities.swap(&3, &3), []);
    assert_eq!(abilities.swap(&8, &9), []);
}

#[test]
fn an_ability_that_leaves_its_slot_is_no_longer_held() {
    let defs = defs();
    let holding = || {
        let mut abilities = all(&defs);
        let _ = abilities.equip(1, &"beam");
        let _ = abilities.equip(2, &"dash");
        hold(&mut abilities, &defs, "beam", 1.0);
        abilities
    };

    assert_eq!(
        seen(holding().unequip(&1)),
        [("beam", HoldCancelled), ("beam", Unequipped)]
    );
    assert_eq!(
        seen(holding().equip(1, &"bolt")),
        [
            ("beam", HoldCancelled),
            ("beam", Unequipped),
            ("bolt", Equipped),
        ]
    );
    assert_eq!(
        seen(holding().swap(&1, &2)),
        [
            ("beam", HoldCancelled),
            ("beam", Equipped),
            ("dash", Equipped),
        ]
    );
    // It stays where it is.
    assert_eq!(holding().equip(1, &"beam"), []);
}

// ---- Their rules ----

#[test]
fn rules_that_make_no_sense_are_refused() {
    let problem = |def| AbilityDefs::new([("bolt", def)]).unwrap_err().problem;
    let new = AbilityDef::new;
    assert_eq!(problem(new().cooldown(-1.0)), BadAbility::Cooldown(-1.0));
    assert_eq!(
        problem(new().cooldown(f64::INFINITY)),
        BadAbility::Cooldown(f64::INFINITY)
    );
    assert_eq!(problem(new().charges(0)), BadAbility::NoCharges);
    assert_eq!(problem(new().cost(-1.0)), BadAbility::Cost(-1.0));
    for (shortest, longest) in [
        (-1.0, None),
        (f64::INFINITY, None),
        (0.0, Some(0.0)),
        (0.0, Some(f64::INFINITY)),
        (2.0, Some(1.0)),
    ] {
        let hold = HoldDef {
            shortest,
            longest,
            ..HoldDef::default()
        };
        assert_eq!(
            problem(new().hold(hold)),
            BadAbility::Hold { shortest, longest }
        );
    }

    let twice = AbilityDefs::new([("a", new()), ("a", new())]);
    let error = twice.unwrap_err();
    assert_eq!(error.to_string(), "ability \"a\" is defined twice");
}
