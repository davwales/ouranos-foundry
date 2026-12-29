//! Saving quests, and reading their definitions from a file.
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used)]

use ouranos_quests::QuestReportKind::{Completed, GoalDone, Progressed};
use ouranos_quests::{Progress, QuestDef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Quest {
    Wolves,
    Savings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Npc {
    Elder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Goal {
    DefeatWolf,
    HoldGold,
    TalkTo(Npc),
}

type Quests = ouranos_quests::Quests<Quest, Goal>;
type QuestDefs = ouranos_quests::QuestDefs<Quest, Goal>;

fn defs() -> QuestDefs {
    QuestDefs::new([
        (
            Quest::Wolves,
            QuestDef::new([(Goal::DefeatWolf, 3.0), (Goal::TalkTo(Npc::Elder), 1.0)]),
        ),
        (Quest::Savings, QuestDef::new([(Goal::HoldGold, 100.0)])),
    ])
    .unwrap()
}

#[test]
fn loading_restores_progress_and_completed_quests() {
    let defs = defs();
    let mut quests = Quests::default();
    let _ = quests.start_all(&defs);
    let _ = quests.reach(&defs, &Goal::HoldGold, 100.0);
    let _ = quests.count(&defs, &Goal::DefeatWolf, 2.0);
    let _ = quests.count(&defs, &Goal::TalkTo(Npc::Elder), 1.0);

    let saved = serde_json::to_string(&quests).unwrap();
    let mut loaded: Quests = serde_json::from_str(&saved).unwrap();

    assert_eq!(loaded, quests);
    assert!(loaded.is_completed(&Quest::Savings));
    assert_eq!(loaded.settle(&defs), []);
    let kinds: Vec<_> = loaded
        .count(&defs, &Goal::DefeatWolf, 1.0)
        .into_iter()
        .map(|report| report.kind)
        .collect();
    let progress = Progress {
        value: 3.0,
        target: 3.0,
    };
    assert_eq!(
        kinds,
        [
            Progressed(Goal::DefeatWolf, progress),
            GoalDone(Goal::DefeatWolf),
            Completed
        ]
    );
}

#[test]
fn a_failed_quest_is_saved_and_a_save_from_before_there_were_any_still_loads() {
    let mut quests = Quests::default();
    let _ = quests.start(&defs(), Quest::Wolves);
    let _ = quests.fail(&Quest::Wolves);
    let saved = serde_json::to_string(&quests).unwrap();
    let loaded: Quests = serde_json::from_str(&saved).unwrap();
    assert!(loaded.is_failed(&Quest::Wolves));

    let old: Quests = serde_json::from_str(r#"{ "active": [], "completed": ["Wolves"] }"#).unwrap();
    assert!(old.is_completed(&Quest::Wolves));
    assert_eq!(old.failed().count(), 0);
}

#[test]
fn a_saved_value_that_makes_no_sense_counts_as_none() {
    let defs = defs();
    let saved = r#"{
        "active": [{ "id": "Wolves", "progress": [["DefeatWolf", -5.0]] }],
        "completed": []
    }"#;
    let mut loaded: Quests = serde_json::from_str(saved).unwrap();

    let first = |quests: &Quests| quests.progress(&defs, &Quest::Wolves).next().unwrap().1;
    assert_eq!(first(&loaded).value, 0.0);
    let _ = loaded.count(&defs, &Goal::DefeatWolf, 1.0);
    assert_eq!(first(&loaded).value, 1.0);
}

#[test]
fn definitions_can_be_read_from_a_file_and_are_checked() {
    let read = serde_json::from_str::<QuestDefs>;

    let read_defs = read(
        r#"{
            "Wolves": [["DefeatWolf", 3], [{ "TalkTo": "Elder" }, 1]],
            "Savings": [["HoldGold", 100]]
        }"#,
    )
    .unwrap();
    assert_eq!(read_defs, defs());

    let error = read(r#"{ "Wolves": [] }"#).unwrap_err();
    assert!(error.to_string().contains("quest Wolves has no goals"));
}
