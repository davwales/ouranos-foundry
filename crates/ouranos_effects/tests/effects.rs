//! The rules of effects: stacking, time, ticks and the order of reports.
#![allow(clippy::unwrap_used)]

use ouranos_effects::EffectReportKind::{Applied, Expired, Refreshed, Removed, Ticked};
use ouranos_effects::{
    Apply, BadEffect, EffectDef, EffectDefs, EffectReport, EffectReportKind, Stacking,
};

type Effects = ouranos_effects::Effects<&'static str, u32>;

fn defs(def: EffectDef) -> EffectDefs<&'static str> {
    EffectDefs::new([("rage", def), ("other", EffectDef::timed(4.0))]).unwrap()
}

fn with_rage(defs: &EffectDefs<&'static str>) -> Effects {
    let mut effects = Effects::default();
    assert_eq!(kind(effects.apply(defs, "rage")), Some(Applied));
    effects
}

fn kind(report: Option<EffectReport<&'static str, u32>>) -> Option<EffectReportKind> {
    report.map(|report| report.kind)
}

fn kinds(reports: Vec<EffectReport<&'static str, u32>>) -> Vec<EffectReportKind> {
    reports.into_iter().map(|report| report.kind).collect()
}

fn remaining(effects: &Effects) -> Option<f64> {
    effects.get(&"rage").unwrap().remaining()
}

#[test]
fn applying_adds_the_effect_and_reports_who_did_it() {
    let defs = defs(EffectDef::timed(10.0));
    let mut effects = Effects::default();

    let report = effects.apply(&defs, Apply::new("rage").by(7)).unwrap();

    assert_eq!(
        report,
        EffectReport {
            id: "rage",
            kind: Applied,
            stacks: 1,
            source: Some(7),
        }
    );
    assert!(effects.has(&"rage"));
    assert_eq!(effects.get(&"rage").unwrap().source(), Some(&7));
    assert_eq!(remaining(&effects), Some(10.0));
}

#[test]
fn an_effect_without_rules_is_not_applied() {
    let mut effects = Effects::default();
    let defs = defs(EffectDef::lasting());
    assert_eq!(effects.apply(&defs, "unheard of"), None);
    assert!(effects.is_empty());
}

#[test]
fn it_expires_when_its_time_runs_out() {
    let defs = defs(EffectDef::timed(1.0));
    let mut effects = with_rage(&defs);

    assert_eq!(effects.advance(&defs, 0.75), []);
    assert_eq!(kinds(effects.advance(&defs, 0.25)), [Expired]);
    assert!(effects.is_empty());
}

#[test]
fn a_lasting_effect_never_expires() {
    let defs = defs(EffectDef::lasting());
    let mut effects = with_rage(&defs);

    assert_eq!(effects.advance(&defs, 1e9), []);
    assert_eq!(remaining(&effects), None);
    assert_eq!(effects.get(&"rage").unwrap().fraction_left(), None);
}

#[test]
fn time_that_makes_no_sense_changes_nothing() {
    let defs = defs(EffectDef::timed(1.0).tick_every(0.5));
    let mut effects = with_rage(&defs);
    let before = effects.clone();

    for dt in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(effects.advance(&defs, dt), []);
    }
    assert_eq!(effects, before);
}

#[test]
fn removing_reports_once_and_then_nothing() {
    let defs = defs(EffectDef::timed(1.0));
    let mut effects = with_rage(&defs);

    assert_eq!(kind(effects.remove(&"rage")), Some(Removed));
    assert_eq!(effects.remove(&"rage"), None);
}

#[test]
fn clearing_ends_every_effect_in_the_order_they_were_gained() {
    let defs = defs(EffectDef::timed(1.0));
    let mut effects = with_rage(&defs);
    let _ = effects.apply(&defs, "other");

    let ended: Vec<_> = effects
        .clear()
        .into_iter()
        .map(|r| (r.id, r.kind))
        .collect();

    assert_eq!(ended, [("rage", Removed), ("other", Removed)]);
    assert!(effects.is_empty());
}

#[test]
fn restart_starts_the_time_again_and_changes_the_source() {
    let defs = defs(EffectDef::timed(10.0));
    let mut effects = with_rage(&defs);
    let _ = effects.advance(&defs, 6.0);

    let report = effects.apply(&defs, Apply::new("rage").by(2).stacks(3));

    assert_eq!(kind(report), Some(Refreshed));
    assert_eq!(remaining(&effects), Some(10.0));
    assert_eq!(effects.get(&"rage").unwrap().source(), Some(&2));
    assert_eq!(effects.get(&"rage").unwrap().stacks(), 1);
}

#[test]
fn add_stack_adds_up_to_the_limit_and_always_starts_the_time_again() {
    let defs = defs(
        EffectDef::timed(10.0)
            .stacking(Stacking::AddStack)
            .max_stacks(3),
    );
    let mut effects = with_rage(&defs);

    for expected in [2, 3, 3] {
        let _ = effects.advance(&defs, 1.0);
        let report = effects.apply(&defs, "rage").unwrap();
        assert_eq!((report.kind, report.stacks), (Refreshed, expected));
        assert_eq!(remaining(&effects), Some(10.0));
    }
}

#[test]
fn add_time_adds_to_what_is_left() {
    let defs = defs(EffectDef::timed(10.0).stacking(Stacking::AddTime));
    let mut effects = with_rage(&defs);
    let _ = effects.advance(&defs, 5.0);

    assert_eq!(kind(effects.apply(&defs, "rage")), Some(Refreshed));

    assert_eq!(remaining(&effects), Some(15.0));
    assert_eq!(effects.get(&"rage").unwrap().fraction_left(), Some(0.75));
}

#[test]
fn ignore_changes_nothing_not_even_the_source() {
    let defs = defs(EffectDef::timed(10.0).stacking(Stacking::Ignore));
    let mut effects = with_rage(&defs);
    let before = effects.clone();

    assert_eq!(effects.apply(&defs, Apply::new("rage").by(9)), None);
    assert_eq!(effects, before);
}

#[test]
fn one_application_can_have_its_own_time_and_stacks() {
    let defs = defs(EffectDef::timed(10.0).stacking(Stacking::AddStack));
    let mut effects = Effects::default();

    let _ = effects.apply(&defs, Apply::new("rage").lasting(2.0).stacks(3));
    assert_eq!(remaining(&effects), Some(2.0));
    assert_eq!(effects.get(&"rage").unwrap().stacks(), 3);

    let _ = effects.apply(&defs, Apply::new("rage").lasting(4.0).stacks(2));
    assert_eq!(remaining(&effects), Some(4.0));
    assert_eq!(effects.get(&"rage").unwrap().stacks(), 5);
}

#[test]
fn an_application_that_lasts_no_time_is_over_on_the_next_step() {
    let defs = defs(EffectDef::timed(10.0));
    for nothing in [0.0, -1.0, f64::NAN] {
        let mut effects = Effects::default();
        let _ = effects.apply(&defs, Apply::new("rage").lasting(nothing));
        assert_eq!(effects.get(&"rage").unwrap().fraction_left(), Some(0.0));
        assert_eq!(kinds(effects.advance(&defs, 0.1)), [Expired]);
    }
}

#[test]
fn stacks_can_be_changed_whatever_the_stacking() {
    let defs = defs(EffectDef::timed(10.0).max_stacks(4));
    let mut effects = with_rage(&defs);
    let _ = effects.advance(&defs, 1.0);

    let report = effects.set_stacks(&defs, &"rage", 9).unwrap();
    assert_eq!((report.kind, report.stacks), (Refreshed, 4));
    assert_eq!(effects.set_stacks(&defs, &"rage", 4), None);
    assert_eq!(remaining(&effects), Some(9.0));

    let report = effects.add_stacks(&defs, &"rage", -3).unwrap();
    assert_eq!((report.kind, report.stacks), (Refreshed, 1));
    let report = effects.add_stacks(&defs, &"rage", -1).unwrap();
    assert_eq!((report.kind, report.stacks), (Removed, 1));
    assert_eq!(effects.add_stacks(&defs, &"rage", 1), None);
}

#[test]
fn the_time_left_can_be_changed_and_running_out_expires_it() {
    let defs = defs(EffectDef::timed(10.0));
    let mut effects = with_rage(&defs);

    assert_eq!(kind(effects.set_remaining(&"rage", 2.0)), Some(Refreshed));
    assert_eq!(effects.get(&"rage").unwrap().fraction_left(), Some(0.2));
    assert_eq!(kind(effects.set_remaining(&"rage", 30.0)), Some(Refreshed));
    assert_eq!(effects.get(&"rage").unwrap().fraction_left(), Some(1.0));

    assert_eq!(kind(effects.add_time(&"rage", 5.0)), Some(Refreshed));
    assert_eq!(remaining(&effects), Some(35.0));
    assert_eq!(kind(effects.add_time(&"rage", -50.0)), Some(Expired));
    assert_eq!(effects.add_time(&"rage", 1.0), None);
}

#[test]
fn a_lasting_effect_has_no_time_to_change() {
    let defs = defs(EffectDef::lasting());
    let mut effects = with_rage(&defs);
    assert_eq!(effects.set_remaining(&"rage", 1.0), None);
    assert_eq!(effects.add_time(&"rage", 1.0), None);
    assert!(effects.has(&"rage"));
}

#[test]
fn ticks_come_at_every_interval_and_before_the_end_at_any_frame_rate() {
    let defs = defs(EffectDef::timed(3.0).tick_every(0.5));
    for frames_per_second in [7.0, 30.0, 60.0, 64.0, 144.0, 1000.0] {
        let mut effects = with_rage(&defs);
        let mut seen = Vec::new();
        while !effects.is_empty() {
            seen.extend(kinds(effects.advance(&defs, 1.0 / frames_per_second)));
        }
        assert_eq!(
            seen,
            [Ticked, Ticked, Ticked, Ticked, Ticked, Ticked, Expired],
            "at {frames_per_second} frames per second"
        );
    }
}

#[test]
fn a_long_step_brings_every_tick_but_none_past_the_end() {
    let defs = defs(EffectDef::timed(2.5).tick_every(1.0));
    let mut effects = with_rage(&defs);
    assert_eq!(
        kinds(effects.advance(&defs, 100.0)),
        [Ticked, Ticked, Expired]
    );
}

#[test]
fn applying_again_neither_skips_nor_doubles_a_tick() {
    let defs = defs(EffectDef::timed(10.0).tick_every(1.0));
    let mut effects = with_rage(&defs);

    assert_eq!(effects.advance(&defs, 0.75), []);
    let _ = effects.apply(&defs, "rage");
    assert_eq!(kinds(effects.advance(&defs, 0.25)), [Ticked]);
}

#[test]
fn effects_report_in_the_order_they_were_gained_ticks_before_their_end() {
    let defs = EffectDefs::new([
        ("rage", EffectDef::timed(1.0).tick_every(1.0)),
        ("other", EffectDef::timed(1.0).tick_every(1.0)),
    ])
    .unwrap();
    let mut effects = Effects::default();
    let _ = effects.apply(&defs, "rage");
    let _ = effects.apply(&defs, "other");

    let seen: Vec<_> = effects
        .advance(&defs, 1.0)
        .into_iter()
        .map(|r| (r.id, r.kind))
        .collect();

    assert_eq!(
        seen,
        [
            ("rage", Ticked),
            ("rage", Expired),
            ("other", Ticked),
            ("other", Expired),
        ]
    );
}

#[test]
fn an_effect_ended_or_renewed_because_of_its_own_tick_reports_in_order() {
    let defs = defs(EffectDef::timed(10.0).tick_every(1.0));

    // Ended: no tick follows.
    let mut effects = with_rage(&defs);
    assert_eq!(kinds(effects.advance(&defs, 1.0)), [Ticked]);
    assert_eq!(kind(effects.remove(&"rage")), Some(Removed));
    assert_eq!(effects.advance(&defs, 5.0), []);

    // Renewed after its last tick, when it is already over: a new effect with ticks of its own.
    let mut effects = with_rage(&defs);
    let last = kinds(effects.advance(&defs, 10.0));
    assert_eq!(last.last(), Some(&Expired));
    assert_eq!(kind(effects.apply(&defs, "rage")), Some(Applied));
    assert_eq!(effects.advance(&defs, 0.5), []);
    assert_eq!(kinds(effects.advance(&defs, 0.5)), [Ticked]);
}

#[test]
fn an_effect_whose_rules_are_gone_ends_on_the_next_step() {
    let mut effects = with_rage(&defs(EffectDef::lasting()));
    let without = EffectDefs::new([("other", EffectDef::lasting())]).unwrap();
    assert_eq!(kinds(effects.advance(&without, 0.1)), [Removed]);
    assert!(effects.is_empty());
}

#[test]
fn rules_that_make_no_sense_are_refused() {
    let problem = |def| EffectDefs::new([("rage", def)]).unwrap_err().problem;
    assert_eq!(problem(EffectDef::timed(0.0)), BadEffect::Duration(0.0));
    assert_eq!(problem(EffectDef::timed(-1.0)), BadEffect::Duration(-1.0));
    assert_eq!(
        problem(EffectDef::timed(1.0).tick_every(0.0)),
        BadEffect::TickEvery(0.0)
    );
    assert_eq!(
        problem(EffectDef::lasting().max_stacks(0)),
        BadEffect::NoStacks
    );

    let twice = EffectDefs::new([("a", EffectDef::lasting()), ("a", EffectDef::lasting())]);
    let error = twice.unwrap_err();
    assert_eq!(error.to_string(), "effect \"a\" is defined twice");
}
