//! The rules of reputation: how a change spreads, bases, pins, tiers and the order of reports.
#![allow(clippy::unwrap_used)]

use ouranos_reputation::{
    BadScope, ReputationDefsError, ReputationId, ReputationReport, ReputationTier, ScopeDef,
    TiersError,
};

type Reputation = ouranos_reputation::Reputation<&'static str>;
type ReputationDefs<T = ()> = ouranos_reputation::ReputationDefs<&'static str, T>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Hostile,
    Neutral,
    Friendly,
}

const TIERS: [(Tier, f32); 3] = [
    (Tier::Hostile, -10.0),
    (Tier::Neutral, 0.0),
    (Tier::Friendly, 10.0),
];

const VALE: [&str; 6] = ["vale", "oakham", "mira", "tobin", "saltmere", "ysolde"];

/// vale ─ oakham ─ mira, tobin
///      └ saltmere ─ ysolde
fn vale() -> ReputationDefs {
    ReputationDefs::new([
        ("ysolde", ScopeDef::under("saltmere")),
        ("mira", ScopeDef::under("oakham")),
        ("tobin", ScopeDef::under("oakham")),
        ("oakham", ScopeDef::under("vale")),
        ("saltmere", ScopeDef::under("vale")),
        ("vale", ScopeDef::top()),
    ])
    .unwrap()
}

/// realm ─ guild ─ chapter ─ member
///       │       └ rival
///       └ hermit
fn realm() -> ReputationDefs<Tier> {
    ReputationDefs::new([
        ("realm", ScopeDef::top().base(12.5)),
        ("guild", ScopeDef::under("realm").factor(0.3).base(-7.25)),
        ("chapter", ScopeDef::under("guild").factor(0.8).base(2.0)),
        ("member", ScopeDef::under("chapter").factor(1.0).base(0.6)),
        ("rival", ScopeDef::under("guild").factor(0.15).base(-3.0)),
        ("hermit", ScopeDef::under("realm").factor(0.0).base(1.5)),
    ])
    .unwrap()
    .with_tiers(TIERS)
    .unwrap()
}

fn standings<const N: usize, T: ReputationTier>(
    reputation: &Reputation,
    defs: &ReputationDefs<T>,
    scopes: [&'static str; N],
) -> [f32; N] {
    scopes.map(|scope| reputation.standing(defs, &scope))
}

fn close(found: &[f32], expected: &[f32]) {
    let same = |(a, b): (&f32, &f32)| (a - b).abs() < 1e-4;
    assert!(
        found.len() == expected.len() && found.iter().zip(expected).all(same),
        "{found:?} is not {expected:?}"
    );
}

fn moves<K: ReputationId, T>(reports: &[ReputationReport<K, T>]) -> Vec<(K, f32, f32)> {
    let of = |report: &ReputationReport<K, T>| (report.id.clone(), report.before, report.after);
    reports.iter().map(of).collect()
}

#[test]
fn a_change_counts_fully_at_its_scope_and_partly_along_its_line_but_never_sideways() {
    let defs = vale();
    for (changed, expected) in [
        ("vale", [8.0, 4.0, 2.0, 2.0, 4.0, 2.0]),
        ("oakham", [4.0, 8.0, 4.0, 4.0, 0.0, 0.0]),
        ("mira", [2.0, 4.0, 8.0, 0.0, 0.0, 0.0]),
        ("ysolde", [2.0, 0.0, 0.0, 0.0, 4.0, 8.0]),
    ] {
        let mut reputation = Reputation::default();
        let _ = reputation.change(&defs, changed, 8.0);
        assert_eq!(standings(&reputation, &defs, VALE), expected, "{changed}");
    }
}

#[test]
fn factors_multiply_along_the_line_and_bases_carry_down_but_not_up() {
    let defs = realm();
    let mut reputation = Reputation::default();
    let all = ["realm", "guild", "chapter", "member", "rival", "hermit"];

    let bases = [12.5, -3.5, -0.8, -0.2, -3.525, 1.5];
    close(&standings(&reputation, &defs, all), &bases);

    for (scope, amount) in [
        ("member", 7.3),
        ("guild", -11.9),
        ("rival", 40.0),
        ("hermit", -6.0),
        ("realm", 3.7),
        ("chapter", -9.0),
    ] {
        let _ = reputation.change(&defs, scope, amount);
    }
    let changed = [14.022, -9.65, -11.132, -10.532, 34.8565, -4.5];
    close(&standings(&reputation, &defs, all), &changed);
}

#[test]
fn a_factor_of_0_cuts_the_line_both_ways() {
    let defs = realm();
    let mut reputation = Reputation::default();

    let up = reputation.change(&defs, "hermit", 3.0);
    assert_eq!(moves(&up), [("hermit", 1.5, 4.5)]);
    let down = reputation.change(&defs, "realm", 10.0);
    assert!(down.iter().all(|report| report.id != "hermit"));
}

#[test]
fn a_change_reports_each_scope_once_first_itself_then_up_then_down() {
    let defs = vale();
    let mut reputation = Reputation::default();

    let middle = reputation.change(&defs, "oakham", 8.0);
    let expected = [
        ("oakham", 0.0, 8.0),
        ("vale", 0.0, 4.0),
        ("mira", 0.0, 4.0),
        ("tobin", 0.0, 4.0),
    ];
    assert_eq!(moves(&middle), expected);

    let leaf = reputation.change(&defs, "mira", -8.0);
    let expected = [
        ("mira", 4.0, -4.0),
        ("oakham", 8.0, 4.0),
        ("vale", 4.0, 2.0),
    ];
    assert_eq!(moves(&leaf), expected);

    let root: Vec<_> = reputation
        .change(&defs, "vale", 1.0)
        .into_iter()
        .map(|report| report.id)
        .collect();
    assert_eq!(
        root,
        ["vale", "oakham", "mira", "tobin", "saltmere", "ysolde"]
    );
}

#[test]
fn one_report_has_the_standing_and_the_tier_before_and_after() {
    let defs = vale().with_tiers(TIERS).unwrap();
    let mut reputation = Reputation::default();

    let reports = reputation.change(&defs, "mira", 10.0);

    let mira = ReputationReport {
        id: "mira",
        before: 0.0,
        after: 10.0,
        tier_before: Tier::Neutral,
        tier_after: Tier::Friendly,
    };
    let oakham = ReputationReport {
        id: "oakham",
        after: 5.0,
        tier_after: Tier::Neutral,
        ..mira
    };
    assert_eq!(reports[..2], [mira, oakham]);
}

#[test]
fn taking_a_change_back_leaves_nothing_behind() {
    let defs = realm();
    let mut reputation = Reputation::default();
    let _ = reputation.change(&defs, "guild", 0.7);
    let before = standings(&reputation, &defs, ["realm", "guild", "member"]);

    let _ = reputation.change(&defs, "member", 7.3);
    let _ = reputation.change(&defs, "member", -7.3);

    let after = standings(&reputation, &defs, ["realm", "guild", "member"]);
    assert_eq!(after, before);
}

#[test]
fn a_pinned_scope_stays_put_and_its_children_inherit_as_before() {
    let defs = realm();
    let mut reputation = Reputation::default();
    let _ = reputation.change(&defs, "guild", 10.0);

    let pin = reputation.pin(&defs, "chapter", 25.0).unwrap();
    close(&[pin.before, pin.after], &[7.2, 25.0]);
    assert_eq!(pin.tier_after, Tier::Friendly);
    assert_eq!(reputation.pinned(&"chapter"), Some(25.0));
    let member = reputation.standing(&defs, &"member");
    close(&[member], &[7.8]);

    // Both are recorded: one made at the pinned scope, and one above it.
    let own = reputation.change(&defs, "chapter", -9.0);
    let above = reputation.change(&defs, "realm", 3.7);
    for reports in [own, above] {
        assert!(reports.iter().all(|report| report.id != "chapter"));
        assert!(reports.iter().any(|report| report.id == "member"));
    }
    assert_eq!(reputation.standing(&defs, &"chapter"), 25.0);
    let member = reputation.standing(&defs, &"member");
    close(&[member], &[-0.312]);

    let unpin = reputation.unpin(&defs, &"chapter").unwrap();
    close(&[unpin.before, unpin.after], &[25.0, -0.912]);
    assert_eq!(reputation.pinned(&"chapter"), None);
}

#[test]
fn a_pin_that_moves_nothing_reports_nothing() {
    let defs = vale();
    let mut reputation = Reputation::default();
    assert_eq!(reputation.unpin(&defs, &"mira"), None);
    assert_eq!(reputation.pin(&defs, "mira", 0.0), None);
    assert_eq!(reputation.pinned(&"mira"), Some(0.0));
    assert_eq!(reputation.unpin(&defs, &"mira"), None);
}

#[test]
fn a_tier_reaches_from_its_lowest_standing_to_the_next_and_the_lowest_covers_all_below() {
    let defs = ReputationDefs::new([("mira", ScopeDef::top())]).unwrap();
    let defs = defs.with_tiers([TIERS[2], TIERS[0], TIERS[1]]).unwrap();
    for (standing, tier) in [
        (-500.0, Tier::Hostile),
        (-0.01, Tier::Hostile),
        (0.0, Tier::Neutral),
        (9.99, Tier::Neutral),
        (10.0, Tier::Friendly),
        (1000.0, Tier::Friendly),
    ] {
        let mut reputation = Reputation::default();
        let _ = reputation.pin(&defs, "mira", standing);
        assert_eq!(reputation.tier(&defs, &"mira"), tier, "{standing}");
    }
}

#[test]
fn numbers_that_make_no_sense_change_nothing_and_large_ones_stay_finite() {
    let defs = vale();
    let mut reputation = Reputation::default();
    let _ = reputation.change(&defs, "mira", 3.0);
    let before = reputation.clone();

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(reputation.change(&defs, "mira", bad), []);
        assert_eq!(reputation.pin(&defs, "mira", bad), None);
    }
    assert_eq!(reputation.change(&defs, "mira", 0.0), []);
    assert_eq!(reputation, before);

    for scope in ["vale", "oakham", "mira", "mira"] {
        let _ = reputation.change(&defs, scope, f32::MAX);
    }
    assert_eq!(reputation.standing(&defs, &"mira"), f32::MAX);
    let _ = reputation.change(&defs, "mira", -f32::MAX);
    assert!(reputation.standing(&defs, &"mira").is_finite());
}

#[test]
fn a_scope_without_rules_has_a_standing_of_0_and_cannot_be_changed() {
    let defs = vale().with_tiers(TIERS).unwrap();
    let mut reputation = Reputation::default();
    assert_eq!(reputation.change(&defs, "nobody", 10.0), []);
    assert_eq!(reputation.pin(&defs, "nobody", 10.0), None);
    assert_eq!(reputation, Reputation::default());
    assert_eq!(reputation.standing(&defs, &"nobody"), 0.0);
    assert_eq!(reputation.tier(&defs, &"nobody"), Tier::Neutral);
}

#[test]
fn a_scope_added_later_shares_in_what_was_done_before() {
    let mut defs = vale().with_tiers(TIERS).unwrap();
    let mut reputation = Reputation::default();
    let _ = reputation.change(&defs, "oakham", 8.0);

    defs.add("alda", ScopeDef::under("oakham")).unwrap();
    assert_eq!(reputation.standing(&defs, &"alda"), 4.0);

    // It takes its place among the others, whenever it was added.
    let ids: Vec<_> = reputation
        .change(&defs, "alda", 8.0)
        .into_iter()
        .chain(reputation.change(&defs, "oakham", 8.0))
        .map(|report| report.id)
        .collect();
    let expected = [
        "alda", "oakham", "vale", "oakham", "vale", "alda", "mira", "tobin",
    ];
    assert_eq!(ids, expected);
}

#[test]
fn a_scope_that_cannot_be_added_leaves_the_rules_as_they_were() {
    let mut defs = vale();
    let problem = |result: Result<(), ReputationDefsError<_>>| result.unwrap_err().problem;

    let orphan = defs.add("alda", ScopeDef::under("nowhere"));
    assert_eq!(problem(orphan), BadScope::UnknownParent("nowhere"));
    let own_parent = defs.add("alda", ScopeDef::under("alda"));
    assert_eq!(problem(own_parent), BadScope::UnknownParent("alda"));
    let twice = defs.add("mira", ScopeDef::top());
    assert_eq!(problem(twice), BadScope::Twice);
    let bad = defs.add("alda", ScopeDef::under("vale").factor(2.0));
    assert_eq!(problem(bad), BadScope::Factor(2.0));

    assert_eq!(defs, vale());
}

#[test]
fn rules_that_make_no_sense_are_an_error() {
    let check = |scopes: &[(&'static str, ScopeDef<&'static str>)]| {
        let error = ReputationDefs::new(scopes.iter().cloned()).unwrap_err();
        (error.id, error.problem)
    };
    let top = || ("vale", ScopeDef::top());

    let unknown = check(&[top(), ("mira", ScopeDef::under("oakham"))]);
    assert_eq!(unknown, ("mira", BadScope::UnknownParent("oakham")));
    // The one that only hangs below the loop is not to blame.
    let a_loop = check(&[
        ("a", ScopeDef::under("b")),
        ("b", ScopeDef::under("c")),
        ("c", ScopeDef::under("b")),
    ]);
    assert_eq!(a_loop, ("b", BadScope::Loop));
    let own_parent = check(&[("a", ScopeDef::under("a"))]);
    assert_eq!(own_parent, ("a", BadScope::Loop));
    assert_eq!(check(&[top(), top()]), ("vale", BadScope::Twice));

    for factor in [-0.1, 1.1, f32::NAN] {
        let (_, problem) = check(&[top(), ("mira", ScopeDef::under("vale").factor(factor))]);
        assert!(matches!(problem, BadScope::Factor(_)), "{factor}");
    }
    for base in [f32::NAN, f32::INFINITY] {
        let (_, problem) = check(&[("vale", ScopeDef::top().base(base))]);
        assert!(matches!(problem, BadScope::Base(_)), "{base}");
    }

    let error = ReputationDefs::new([("mira", ScopeDef::under("oakham"))]).unwrap_err();
    let expected = r#"scope "mira" belongs to "oakham", which is not defined"#;
    assert_eq!(error.to_string(), expected);
}

#[test]
fn tiers_that_do_not_rise_with_their_standings_are_an_error() {
    let check = |tiers: &[(Tier, f32)]| vale().with_tiers(tiers.iter().copied()).unwrap_err();
    let not_above = |tier, below| TiersError::NotAbove { tier, below };

    assert_eq!(check(&[]), TiersError::Empty);
    let (hostile, neutral) = (Tier::Hostile, Tier::Neutral);
    for standing in [-10.0, -20.0, f32::NAN] {
        let found = check(&[(hostile, -10.0), (neutral, standing)]);
        assert_eq!(found, not_above(neutral, hostile));
    }
    let twice = check(&[(neutral, 0.0), (neutral, 5.0)]);
    assert_eq!(twice, not_above(neutral, neutral));
}
