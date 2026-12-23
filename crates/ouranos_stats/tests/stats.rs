//! The rules of stats: the formula, sources, limits and what is reported.
#![allow(clippy::unwrap_used)]

use ouranos_stats::{BadStat, Change, Modifier, StatDef, StatDefs, StatReport};

const STRENGTH: &str = "strength";
const SPEED: &str = "speed";

type Stats = ouranos_stats::Stats<&'static str, &'static str>;

fn defs(strength: StatDef) -> StatDefs<&'static str> {
    StatDefs::new([(STRENGTH, strength), (SPEED, StatDef::new(5.0))]).unwrap()
}

/// The strength of someone with this base and these modifiers, each from a source of its own.
fn strength(base: f32, changes: &[Modifier<&'static str>]) -> f32 {
    const SOURCES: [&str; 6] = ["a", "b", "c", "d", "e", "f"];
    let mut stats = Stats::new([(STRENGTH, base)]);
    for (source, change) in SOURCES.into_iter().zip(changes) {
        stats.set_modifiers(source, [*change]);
    }
    stats.value(&defs(StatDef::default()), &STRENGTH)
}

fn add(amount: f32) -> Modifier<&'static str> {
    Modifier::add(STRENGTH, amount)
}

fn percent(part: f32) -> Modifier<&'static str> {
    Modifier::percent(STRENGTH, part)
}

fn multiply(factor: f32) -> Modifier<&'static str> {
    Modifier::multiply(STRENGTH, factor)
}

fn override_to(value: f32, priority: i32) -> Modifier<&'static str> {
    Modifier::override_to(STRENGTH, value, priority)
}

fn moved(id: &'static str, before: f32, after: f32) -> StatReport<&'static str> {
    StatReport { id, before, after }
}

#[test]
fn a_stat_starts_at_its_definition_until_it_has_a_base_of_its_own() {
    let defs = defs(StatDef::new(12.0));
    let mut stats = Stats::default();
    assert_eq!(stats.value(&defs, &STRENGTH), 12.0);
    assert_eq!(stats.base(&defs, &STRENGTH), 12.0);

    stats.set_base(STRENGTH, 14.0);
    assert_eq!(stats.value(&defs, &STRENGTH), 14.0);
    assert_eq!(stats.base(&defs, &STRENGTH), 14.0);
    assert_eq!(stats.value(&defs, &SPEED), 5.0);
}

#[test]
fn a_stat_without_a_definition_starts_at_0_and_has_no_limits() {
    let defs = defs(StatDef::default());
    let mut stats = Stats::default();
    assert_eq!(stats.value(&defs, &"luck"), 0.0);

    stats.set_modifiers("clover", [Modifier::add("luck", -3.0)]);
    assert_eq!(stats.value(&defs, &"luck"), -3.0);
}

#[test]
fn adds_come_first_then_percents_then_factors() {
    let value = strength(10.0, &[multiply(2.0), percent(0.2), add(5.0), percent(0.3)]);
    assert_eq!(value, 45.0);

    let value = strength(
        7.3,
        &[
            add(1.1),
            add(-0.45),
            percent(0.125),
            percent(-0.4),
            multiply(1.1),
            multiply(0.9),
        ],
    );
    assert_eq!(value, 5.706_113_3);

    let value = strength(100.0, &[add(-250.0), percent(-0.5), multiply(1.5)]);
    assert_eq!(value, -112.5);
}

#[test]
fn the_same_modifiers_in_any_order_give_exactly_the_same_value() {
    // Combined in the order they were given, these differ in the last digit.
    let mut changes = [
        add(0.1),
        add(0.7),
        add(-0.45),
        multiply(1.1),
        multiply(0.9),
        multiply(1.3),
    ];
    let expected = strength(7.3, &changes);

    // Heap's algorithm: every order there is.
    let mut counters = [0; 6];
    let mut orders = 1;
    let mut i = 1;
    while i < changes.len() {
        if counters[i] < i {
            changes.swap(if i % 2 == 0 { 0 } else { counters[i] }, i);
            assert_eq!(strength(7.3, &changes), expected, "{changes:?}");
            orders += 1;
            counters[i] += 1;
            i = 1;
        } else {
            counters[i] = 0;
            i += 1;
        }
    }
    assert_eq!(orders, 720);
}

#[test]
fn the_highest_override_wins_and_the_latest_of_equals() {
    let highest = [add(100.0), override_to(3.0, 5), override_to(1.0, 1)];
    assert_eq!(strength(10.0, &highest), 3.0);

    let equal = [override_to(3.0, 0), override_to(7.0, 0), multiply(2.0)];
    assert_eq!(strength(10.0, &equal), 7.0);
}

#[test]
fn limits_hold_for_the_value_but_not_for_the_base() {
    let defs = defs(StatDef::new(50.0).min(0.0).max(100.0));
    let mut stats = Stats::default();

    stats.set_modifiers("potion", [multiply(3.0)]);
    assert_eq!(stats.value(&defs, &STRENGTH), 100.0);
    stats.set_modifiers("potion", [override_to(-1.0, 0)]);
    assert_eq!(stats.value(&defs, &STRENGTH), 0.0);

    stats.set_modifiers("potion", [add(30.0)]);
    stats.set_base(STRENGTH, -20.0);
    assert_eq!(stats.base(&defs, &STRENGTH), -20.0);
    assert_eq!(stats.value(&defs, &STRENGTH), 10.0);
}

#[test]
fn removing_a_source_takes_everything_it_gave_and_nothing_else() {
    let defs = defs(StatDef::new(10.0));
    let mut stats = Stats::default();
    stats.set_modifiers("sword", [add(5.0), Modifier::add(SPEED, 1.0)]);
    stats.set_modifiers("boots", [Modifier::add(SPEED, 2.0)]);

    stats.remove_modifiers(&"sword");

    assert_eq!(stats.value(&defs, &STRENGTH), 10.0);
    assert_eq!(stats.value(&defs, &SPEED), 7.0);
}

#[test]
fn equal_modifiers_from_two_sources_both_count() {
    let defs = defs(StatDef::new(10.0));
    let mut stats = Stats::default();
    stats.set_modifiers("left ring", [add(3.0)]);
    stats.set_modifiers("right ring", [add(3.0)]);
    assert_eq!(stats.value(&defs, &STRENGTH), 16.0);

    stats.remove_modifiers(&"left ring");
    assert_eq!(stats.value(&defs, &STRENGTH), 13.0);
}

#[test]
fn a_source_gives_only_what_it_was_last_set_to() {
    let defs = defs(StatDef::new(10.0));
    let mut stats = Stats::default();
    stats.set_modifiers("hand", [add(5.0), add(5.0)]);
    assert_eq!(stats.value(&defs, &STRENGTH), 20.0);

    stats.set_modifiers("hand", [percent(0.5)]);
    assert_eq!(stats.value(&defs, &STRENGTH), 15.0);

    stats.set_modifiers("hand", []);
    assert_eq!(stats, Stats::default());
}

#[test]
fn setting_the_same_modifiers_again_changes_nothing_not_even_their_order() {
    let mut stats = Stats::default();
    stats.set_modifiers("sword", [add(5.0), override_to(1.0, 0)]);
    stats.set_modifiers("curse", [override_to(2.0, 0)]);
    let before = stats.clone();

    stats.set_modifiers("sword", [add(5.0), override_to(1.0, 0)]);
    assert_eq!(stats, before);
}

#[test]
fn the_modifiers_of_a_stat_are_listed_with_their_source_in_order() {
    let mut stats = Stats::default();
    stats.set_modifiers("sword", [add(5.0), Modifier::add(SPEED, -1.0)]);
    stats.set_modifiers("rage", [percent(0.5)]);

    let listed: Vec<_> = stats.modifiers(&STRENGTH).collect();
    let expected = [
        (&"sword", Change::Add(5.0)),
        (&"rage", Change::Percent(0.5)),
    ];
    assert_eq!(listed, expected);
}

#[test]
fn a_change_reports_the_final_value_and_only_if_it_moved() {
    let defs = defs(StatDef::new(10.0).max(12.0));
    let mut stats = Stats::default();

    let reports = stats.change(&defs, |stats| stats.set_modifiers("a", [add(5.0)]));
    assert_eq!(reports, [moved(STRENGTH, 10.0, 12.0)]);
    let reports = stats.change(&defs, |stats| stats.set_modifiers("b", [add(1.0)]));
    assert_eq!(reports, []);
    let reports = stats.change(&defs, |stats| stats.set_base(STRENGTH, 0.0));
    assert_eq!(reports, [moved(STRENGTH, 12.0, 6.0)]);
    let reports = stats.change(&defs, |stats| stats.remove_modifiers(&"a"));
    assert_eq!(reports, [moved(STRENGTH, 6.0, 1.0)]);
    let reports = stats.change(&defs, |stats| stats.remove_modifiers(&"a"));
    assert_eq!(reports, []);
}

#[test]
fn a_change_reports_each_stat_once_in_the_order_of_their_ids() {
    let defs = defs(StatDef::new(10.0));
    let mut stats = Stats::default();

    let reports = stats.change(&defs, |stats| {
        stats.set_modifiers("sword", [add(1.0), Modifier::add(SPEED, 1.0), add(2.0)]);
        stats.set_modifiers("rage", [percent(1.0)]);
    });

    let expected = [moved(SPEED, 5.0, 6.0), moved(STRENGTH, 10.0, 26.0)];
    assert_eq!(reports, expected);
}

#[test]
fn a_swap_reports_the_difference_and_nothing_if_there_is_none() {
    let defs = defs(StatDef::new(100.0));
    let mut stats = Stats::default();
    stats.set_modifiers("cursed helmet", [add(-50.0)]);

    let reports = stats.change(&defs, |stats| {
        stats.remove_modifiers(&"cursed helmet");
        stats.set_modifiers("blessed helmet", [add(50.0)]);
    });
    assert_eq!(reports, [moved(STRENGTH, 50.0, 150.0)]);

    let reports = stats.change(&defs, |stats| {
        stats.remove_modifiers(&"blessed helmet");
        stats.set_modifiers("blessed cap", [add(50.0)]);
    });
    assert_eq!(reports, []);

    let reports = stats.change(&defs, |stats| stats.remove_modifiers(&"blessed cap"));
    assert_eq!(reports, [moved(STRENGTH, 150.0, 100.0)]);
}

#[test]
fn numbers_that_are_not_finite_are_left_out() {
    let defs = defs(StatDef::new(10.0));
    let mut stats = Stats::new([(STRENGTH, f32::NAN), (SPEED, 6.0)]);

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        stats.set_base(SPEED, bad);
        let all = [add(bad), percent(bad), multiply(bad), override_to(bad, 0)];
        stats.set_modifiers("broken", all);
        assert_eq!(stats, Stats::new([(SPEED, 6.0)]));
    }

    stats.set_modifiers("broken", [add(f32::NAN), add(1.0)]);
    assert_eq!(stats.value(&defs, &STRENGTH), 11.0);
}

#[test]
fn a_value_is_finite_however_large_its_modifiers() {
    let huge = [multiply(f32::MAX), multiply(10.0)];
    assert_eq!(strength(1.0, &huge), f32::MAX);
    assert_eq!(strength(-1.0, &huge), f32::MIN);

    let mut stats = Stats::new([(STRENGTH, 1.0)]);
    stats.set_modifiers("a", huge.into_iter().chain([multiply(0.0)]));
    let value = stats.value(&defs(StatDef::default()), &STRENGTH);
    assert!(value.is_finite());
}

#[test]
fn definitions_that_make_no_sense_are_refused() {
    let problem = |def| StatDefs::new([(STRENGTH, def)]).unwrap_err().problem;
    let infinite = BadStat::NotFinite(f32::INFINITY);
    assert_eq!(problem(StatDef::new(f32::INFINITY)), infinite);
    assert_eq!(problem(StatDef::new(1.0).min(f32::INFINITY)), infinite);
    assert_eq!(problem(StatDef::new(1.0).max(f32::INFINITY)), infinite);
    assert!(matches!(
        problem(StatDef::new(f32::NAN)),
        BadStat::NotFinite(_)
    ));
    assert_eq!(
        problem(StatDef::new(1.0).min(10.0).max(5.0)),
        BadStat::MinAboveMax {
            min: 10.0,
            max: 5.0
        }
    );
    assert!(StatDefs::new([(STRENGTH, StatDef::new(1.0).min(5.0).max(5.0))]).is_ok());

    let twice = StatDefs::new([("a", StatDef::new(1.0)), ("a", StatDef::new(2.0))]);
    let error = twice.unwrap_err();
    assert_eq!(error.to_string(), "stat \"a\" is defined twice");
}
