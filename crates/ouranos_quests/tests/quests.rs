//! The rules of quests: progress, completion, the order of reports, and definitions that changed.
#![allow(clippy::unwrap_used)]

use ouranos_quests::QuestReportKind::{
    Abandoned, Completed, Failed, Forgotten, GoalDone, Progressed, Started,
};
use ouranos_quests::{BadQuest, Progress, QuestDef, QuestReport, QuestReportKind};

type Quests = ouranos_quests::Quests<&'static str, &'static str>;
type QuestDefs = ouranos_quests::QuestDefs<&'static str, &'static str>;
type Report = QuestReport<&'static str, &'static str>;
type Kind = QuestReportKind<&'static str>;

/// `hunt` and `cull` share the wolves. By id, `cull` comes first.
fn defs() -> QuestDefs {
    QuestDefs::new([
        ("hunt", QuestDef::new([("wolf", 3.0), ("elder", 1.0)])),
        ("cull", QuestDef::new([("boar", 2.0), ("wolf", 2.0)])),
        ("save up", QuestDef::new([("gold", 100.0)])),
    ])
    .unwrap()
}

fn only(id: &'static str, goals: &[(&'static str, f32)]) -> QuestDefs {
    QuestDefs::new([(id, QuestDef::new(goals.iter().copied()))]).unwrap()
}

fn started(defs: &QuestDefs, ids: &[&'static str]) -> Quests {
    let mut quests = Quests::default();
    for id in ids {
        assert_eq!(kind(quests.start(defs, id)), Some(Started));
    }
    quests
}

fn kind(report: Option<Report>) -> Option<Kind> {
    report.map(|report| report.kind)
}

fn all(reports: Vec<Report>) -> Vec<(&'static str, Kind)> {
    reports.into_iter().map(|r| (r.id, r.kind)).collect()
}

fn progressed(goal: &'static str, value: f32, target: f32) -> Kind {
    Progressed(goal, Progress { value, target })
}

fn values(quests: &Quests, defs: &QuestDefs, id: &'static str) -> Vec<(&'static str, f32)> {
    quests
        .progress(defs, &id)
        .map(|(goal, progress)| (*goal, progress.value))
        .collect()
}

#[test]
fn a_started_quest_is_active_and_at_zero() {
    let defs = defs();
    let mut quests = Quests::default();

    let report = quests.start(&defs, "hunt").unwrap();

    assert_eq!((report.id, report.kind), ("hunt", Started));
    assert!(quests.is_active(&"hunt"));
    assert!(!quests.is_completed(&"hunt"));
    assert_eq!(
        values(&quests, &defs, "hunt"),
        [("wolf", 0.0), ("elder", 0.0)]
    );
}

#[test]
fn a_quest_that_is_active_or_not_defined_is_not_started() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);
    let _ = quests.count(&defs, &"wolf", 1.0);
    let before = quests.clone();

    assert_eq!(quests.start(&defs, "hunt"), None);
    assert_eq!(quests.start(&defs, "unheard of"), None);
    assert_eq!(quests, before);
}

#[test]
fn counting_adds_up_and_stops_at_the_target() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);

    let first = quests.count(&defs, &"wolf", 2.0);
    let last = quests.count(&defs, &"wolf", 5.0);
    let beyond = quests.count(&defs, &"wolf", 1.0);

    assert_eq!(all(first), [("hunt", progressed("wolf", 2.0, 3.0))]);
    assert_eq!(
        all(last),
        [
            ("hunt", progressed("wolf", 3.0, 3.0)),
            ("hunt", GoalDone("wolf"))
        ]
    );
    assert_eq!(beyond, []);
    assert!(quests.is_active(&"hunt"));
}

#[test]
fn reaching_keeps_the_highest_value() {
    let defs = defs();
    let mut quests = started(&defs, &["save up"]);

    assert_eq!(quests.reach(&defs, &"gold", 40.0).len(), 1);
    assert_eq!(quests.reach(&defs, &"gold", 25.0), []);
    assert_eq!(quests.reach(&defs, &"gold", 40.0), []);
    assert_eq!(
        all(quests.reach(&defs, &"gold", 70.0)),
        [("save up", progressed("gold", 70.0, 100.0))]
    );
    assert_eq!(
        all(quests.reach(&defs, &"gold", 250.0)),
        [
            ("save up", progressed("gold", 100.0, 100.0)),
            ("save up", GoalDone("gold")),
            ("save up", Completed),
        ]
    );
}

#[test]
fn amounts_of_zero_or_less_or_that_are_no_number_change_nothing() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);
    let _ = quests.count(&defs, &"wolf", 1.0);
    let before = quests.clone();

    for amount in [0.0, -2.0, f32::NAN, f32::NEG_INFINITY] {
        assert_eq!(quests.count(&defs, &"wolf", amount), []);
        assert_eq!(quests.reach(&defs, &"wolf", amount), []);
    }
    assert_eq!(quests, before);
}

#[test]
fn an_endless_amount_only_meets_the_target() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);
    let _ = quests.count(&defs, &"wolf", f32::INFINITY);
    assert_eq!(
        values(&quests, &defs, "hunt"),
        [("wolf", 3.0), ("elder", 0.0)]
    );
}

#[test]
fn goals_are_done_in_any_order_and_the_last_one_completes_the_quest() {
    let defs = defs();
    for (first, second) in [("wolf", "elder"), ("elder", "wolf")] {
        let mut quests = started(&defs, &["hunt"]);
        let _ = quests.count(&defs, &first, 3.0);
        assert!(quests.is_active(&"hunt"));

        let kinds: Vec<_> = quests
            .count(&defs, &second, 3.0)
            .into_iter()
            .map(|report| report.kind)
            .collect();

        assert!(matches!(kinds[0], Progressed(goal, _) if goal == second));
        assert_eq!(kinds[1..], [GoalDone(second), Completed]);
        assert!(!quests.is_active(&"hunt"));
        assert!(quests.is_completed(&"hunt"));
    }
}

#[test]
fn a_shared_goal_moves_quest_by_quest_in_the_order_they_were_started() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt", "cull"]);
    let _ = quests.count(&defs, &"boar", 2.0);

    let reports = quests.count(&defs, &"wolf", 2.0);
    assert_eq!(
        all(reports),
        [
            ("hunt", progressed("wolf", 2.0, 3.0)),
            ("cull", progressed("wolf", 2.0, 2.0)),
            ("cull", GoalDone("wolf")),
            ("cull", Completed),
        ]
    );
    assert_eq!(quests.active().collect::<Vec<_>>(), [&"hunt"]);
}

#[test]
fn a_quest_that_completes_does_not_hide_the_next_one() {
    let defs = defs();
    let mut quests = started(&defs, &["cull", "hunt"]);
    let _ = quests.count(&defs, &"boar", 2.0);

    let reports = quests.count(&defs, &"wolf", 2.0);

    assert_eq!(
        reports.last().unwrap().kind,
        progressed("wolf", 2.0, 3.0),
        "of the hunt"
    );
    assert_eq!(reports.len(), 4);
}

#[test]
fn a_completed_quest_stays_completed() {
    let defs = defs();
    let mut quests = started(&defs, &["save up"]);
    let _ = quests.count(&defs, &"gold", 100.0);

    assert_eq!(quests.start(&defs, "save up"), None);
    assert_eq!(quests.abandon(&"save up"), None);
    assert_eq!(quests.count(&defs, &"gold", 1.0), []);
    assert_eq!(quests.completed().collect::<Vec<_>>(), [&"save up"]);
    assert_eq!(values(&quests, &defs, "save up"), [("gold", 100.0)]);
}

#[test]
fn an_abandoned_quest_starts_from_zero() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);
    let _ = quests.count(&defs, &"wolf", 2.0);

    assert_eq!(kind(quests.abandon(&"hunt")), Some(Abandoned));
    assert_eq!(quests.abandon(&"hunt"), None);
    assert_eq!(quests.count(&defs, &"wolf", 1.0), []);
    assert!(!quests.is_active(&"hunt"));

    assert_eq!(kind(quests.start(&defs, "hunt")), Some(Started));
    assert_eq!(
        values(&quests, &defs, "hunt"),
        [("wolf", 0.0), ("elder", 0.0)]
    );
}

#[test]
fn a_failed_quest_is_over_and_cannot_be_started_again() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt", "cull"]);
    let _ = quests.count(&defs, &"wolf", 1.0);

    assert_eq!(kind(quests.fail(&"hunt")), Some(Failed));
    assert_eq!(quests.fail(&"hunt"), None);
    assert!(quests.is_failed(&"hunt"));
    assert!(!quests.is_active(&"hunt") && !quests.is_completed(&"hunt"));
    assert_eq!(quests.failed().collect::<Vec<_>>(), [&"hunt"]);

    // Neither by itself, nor with all others, and no deed counts for it.
    assert_eq!(quests.start(&defs, "hunt"), None);
    assert_eq!(all(quests.start_all(&defs)), [("save up", Started)]);
    assert_eq!(quests.count(&defs, &"elder", 1.0), []);
    assert_eq!(quests.complete(&"hunt"), None);
    assert_eq!(quests.settle(&only("other", &[("wolf", 1.0)])).len(), 2);
    assert!(quests.is_failed(&"hunt"));
}

#[test]
fn only_an_active_quest_can_fail() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);
    let _ = quests.complete(&"hunt");
    assert_eq!(quests.fail(&"hunt"), None);
    assert_eq!(quests.fail(&"cull"), None);
    assert!(quests.is_completed(&"hunt"));
    assert_eq!(quests.failed().count(), 0);
}

#[test]
fn a_quest_that_ended_can_be_done_again_once_it_is_forgotten() {
    let defs = defs();
    let mut quests = started(&defs, &["cull", "hunt"]);
    let _ = quests.count(&defs, &"wolf", 1.0);
    assert_eq!(quests.forget(&"cull"), None);
    assert_eq!(quests.forget(&"save up"), None);
    assert!(quests.is_active(&"cull"));

    let _ = quests.fail(&"cull");
    let _ = quests.complete(&"hunt");
    for id in ["cull", "hunt"] {
        assert_eq!(kind(quests.forget(&id)), Some(Forgotten));
        assert_eq!(quests.forget(&id), None);
        assert_eq!(kind(quests.start(&defs, id)), Some(Started));
        assert!(
            values(&quests, &defs, id)
                .iter()
                .all(|(_, value)| *value == 0.0)
        );
    }

    let _ = quests.count(&defs, &"boar", 2.0);
    let again = all(quests.count(&defs, &"wolf", 2.0));
    assert!(again.contains(&("cull", Completed)));
}

#[test]
fn the_progress_of_one_goal_is_the_one_in_the_list() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);
    let _ = quests.count(&defs, &"wolf", 2.0);
    let wolves = |value| {
        let target = 3.0;
        Some(Progress { value, target })
    };
    assert_eq!(quests.progress_of(&defs, &"hunt", &"wolf"), wolves(2.0));
    let _ = quests.complete(&"hunt");
    assert_eq!(quests.progress_of(&defs, &"hunt", &"wolf"), wolves(3.0));
    assert_eq!(quests.progress_of(&defs, &"hunt", &"boar"), None);
    assert_eq!(quests.progress_of(&defs, &"unknown", &"wolf"), None);
}

#[test]
fn completing_by_hand_works_once_whatever_the_progress() {
    let defs = defs();
    let mut quests = started(&defs, &["hunt"]);
    let _ = quests.count(&defs, &"wolf", 1.0);

    assert_eq!(kind(quests.complete(&"hunt")), Some(Completed));
    assert_eq!(quests.complete(&"hunt"), None);
    assert_eq!(quests.complete(&"cull"), None, "it was never started");

    assert_eq!(quests.completed().collect::<Vec<_>>(), [&"hunt"]);
    let mut progress = quests.progress(&defs, &"hunt");
    assert!(progress.all(|(_, progress)| progress.is_done()));
}

#[test]
fn starting_all_leaves_out_what_is_active_or_completed() {
    let defs = defs();
    let mut quests = started(&defs, &["save up", "hunt"]);
    let _ = quests.count(&defs, &"gold", 100.0);

    assert_eq!(all(quests.start_all(&defs)), [("cull", Started)]);
    assert_eq!(quests.start_all(&defs), []);

    let everything = all(Quests::default().start_all(&defs));
    let in_order_of_id = [("cull", Started), ("hunt", Started), ("save up", Started)];
    assert_eq!(everything, in_order_of_id);
}

#[test]
fn progress_is_told_in_the_order_of_the_definition_and_as_a_fraction() {
    let defs = defs();
    let mut quests = started(&defs, &["cull"]);
    let _ = quests.count(&defs, &"wolf", 1.0);

    let progress: Vec<_> = quests
        .progress(&defs, &"cull")
        .map(|(goal, progress)| (*goal, progress.fraction(), progress.is_done()))
        .collect();
    assert_eq!(progress, [("boar", 0.0, false), ("wolf", 0.5, false)]);

    assert_eq!(values(&quests, &defs, "save up"), [("gold", 0.0)]);
    assert_eq!(values(&quests, &defs, "unheard of"), []);
}

#[test]
fn a_quest_that_is_met_since_a_target_was_lowered_completes_when_it_settles() {
    let mut quests = started(&defs(), &["hunt"]);
    let _ = quests.count(&defs(), &"wolf", 2.0);
    let _ = quests.count(&defs(), &"elder", 1.0);
    let lowered = only("hunt", &[("wolf", 1.0), ("elder", 1.0)]);

    assert_eq!(
        values(&quests, &lowered, "hunt"),
        [("wolf", 1.0), ("elder", 1.0)]
    );
    assert_eq!(quests.count(&lowered, &"wolf", 1.0), []);
    assert_eq!(all(quests.settle(&lowered)), [("hunt", Completed)]);
    assert_eq!(quests.settle(&lowered), []);
    assert!(quests.is_completed(&"hunt"));
}

#[test]
fn a_goal_that_is_met_since_its_target_was_lowered_counts_as_done() {
    let mut quests = started(&defs(), &["hunt"]);
    let _ = quests.count(&defs(), &"wolf", 2.0);
    let lowered = only("hunt", &[("wolf", 1.0), ("elder", 1.0)]);

    assert_eq!(quests.settle(&lowered), []);
    assert_eq!(
        all(quests.count(&lowered, &"elder", 1.0)),
        [
            ("hunt", progressed("elder", 1.0, 1.0)),
            ("hunt", GoalDone("elder")),
            ("hunt", Completed),
        ]
    );
}

#[test]
fn a_raised_target_has_to_be_met() {
    let mut quests = started(&defs(), &["hunt"]);
    let _ = quests.count(&defs(), &"wolf", 3.0);
    let raised = only("hunt", &[("wolf", 4.0)]);

    assert_eq!(quests.settle(&raised), []);
    assert_eq!(
        all(quests.count(&raised, &"wolf", 1.0)),
        [
            ("hunt", progressed("wolf", 4.0, 4.0)),
            ("hunt", GoalDone("wolf")),
            ("hunt", Completed),
        ]
    );
}

#[test]
fn a_goal_that_was_added_starts_at_zero() {
    let mut quests = started(&defs(), &["hunt", "save up"]);
    let _ = quests.count(&defs(), &"wolf", 3.0);
    let _ = quests.count(&defs(), &"gold", 100.0);
    let added = QuestDefs::new([
        ("hunt", QuestDef::new([("bear", 1.0), ("wolf", 3.0)])),
        ("save up", QuestDef::new([("gold", 100.0), ("bank", 1.0)])),
    ])
    .unwrap();

    assert_eq!(quests.settle(&added), []);
    assert_eq!(
        values(&quests, &added, "hunt"),
        [("bear", 0.0), ("wolf", 3.0)]
    );
    assert!(quests.is_active(&"hunt"));
    assert!(quests.is_completed(&"save up"), "once is enough");
}

#[test]
fn a_goal_that_was_taken_out_no_longer_holds_the_quest_up() {
    let mut quests = started(&defs(), &["hunt", "cull"]);
    let _ = quests.count(&defs(), &"elder", 1.0);
    let without_wolves = QuestDefs::new([
        ("hunt", QuestDef::new([("elder", 1.0)])),
        ("cull", QuestDef::new([("boar", 2.0)])),
    ])
    .unwrap();

    assert_eq!(quests.count(&without_wolves, &"wolf", 1.0), []);
    assert_eq!(all(quests.settle(&without_wolves)), [("hunt", Completed)]);
    assert_eq!(quests.active().collect::<Vec<_>>(), [&"cull"]);
}

#[test]
fn a_quest_that_is_no_longer_defined_is_abandoned_when_it_settles() {
    let mut quests = started(&defs(), &["save up", "hunt", "cull"]);
    let _ = quests.count(&defs(), &"gold", 100.0);
    let fewer = only("cull", &[("boar", 2.0), ("wolf", 2.0)]);

    assert_eq!(all(quests.settle(&fewer)), [("hunt", Abandoned)]);
    assert_eq!(quests.active().collect::<Vec<_>>(), [&"cull"]);
    assert!(quests.is_completed(&"save up"), "it was done all the same");
}

#[test]
fn a_definition_that_makes_no_sense_is_an_error() {
    let problem = |goals: &[(&'static str, f32)]| {
        QuestDefs::new([("odd", QuestDef::new(goals.iter().copied()))])
            .unwrap_err()
            .problem
    };

    assert_eq!(problem(&[]), BadQuest::NoGoals);
    for target in [0.0, -1.0, f32::INFINITY] {
        assert_eq!(
            problem(&[("wolf", target)]),
            BadQuest::Target("wolf", target)
        );
    }
    assert!(matches!(
        problem(&[("wolf", f32::NAN)]),
        BadQuest::Target("wolf", target) if target.is_nan()
    ));
    let twice = [("wolf", 1.0), ("boar", 1.0), ("wolf", 2.0)];
    assert_eq!(problem(&twice), BadQuest::GoalTwice("wolf"));

    let quest = || ("same", QuestDef::new([("wolf", 1.0)]));
    let error = QuestDefs::new([quest(), quest()]).unwrap_err();
    assert_eq!(error.problem, BadQuest::Twice);
    assert_eq!(error.to_string(), "quest \"same\" is defined twice");
}
