//! Saving in the background: what is saved, in which order, and who hears of it.
#![allow(clippy::unwrap_used)]

use std::fs;

use ouranos_saves::{FinishedSave, SaveError};

mod common;
use common::{Folder, at, coins, coins_in};

/// How each save went, once all of them are done.
fn all_finished(slots: &common::SaveSlots) -> Vec<FinishedSave> {
    let _ = slots.slots();
    slots.finished()
}

#[test]
fn a_hundred_saves_in_a_row_are_written_in_order() {
    let folder = Folder::new("a_hundred_saves");
    let mut slots = folder.slots();
    for count in 0..100 {
        slots.save_in_background("a", &coins(count), &at("cave"));
    }

    // Loading waits for them all.
    assert_eq!(coins_in(&slots, "a"), 99);
    let finished = slots.finished();
    assert_eq!(finished.len(), 100);
    assert!(
        finished
            .iter()
            .all(|save| save.slot == "a" && save.result.is_ok())
    );
    assert!(slots.finished().is_empty(), "each is reported once");

    fs::write(folder.join("a.save"), "garbage").unwrap();
    assert_eq!(coins_in(&slots, "a"), 98);
}

#[test]
fn it_saves_the_state_of_the_moment_it_was_asked() {
    let folder = Folder::new("the_state_of_the_moment");
    let mut slots = folder.slots();
    let mut data = coins(1);
    slots.save_in_background("a", &data, &at("cave"));
    data.set("coins", &2).unwrap();
    slots.save_in_background("b", &data, &at("cave"));
    data.clear();

    assert_eq!(coins_in(&slots, "a"), 1);
    assert_eq!(coins_in(&slots, "b"), 2);
}

#[test]
fn everything_else_waits_for_saves_in_the_background() {
    let folder = Folder::new("everything_else_waits");
    let mut slots = folder.slots();
    let busy = |slots: &mut common::SaveSlots, slot: &str| {
        for count in 0..20 {
            slots.save_in_background(slot, &coins(count), &at("cave"));
        }
    };

    busy(&mut slots, "listed");
    assert_eq!(slots.slots().unwrap(), ["listed"]);

    busy(&mut slots, "read");
    assert_eq!(slots.header("read").unwrap().metadata, Some(at("cave")));

    busy(&mut slots, "saved");
    slots.save("saved", &coins(99), &at("cave")).unwrap();
    assert_eq!(all_finished(&slots).len(), 60);
    assert_eq!(coins_in(&slots, "saved"), 99);

    busy(&mut slots, "deleted");
    assert!(slots.delete("deleted").unwrap());
    assert_eq!(all_finished(&slots).len(), 20);
    assert_eq!(slots.slots().unwrap(), ["listed", "read", "saved"]);
}

#[test]
fn quitting_waits_for_the_last_save() {
    let folder = Folder::new("quitting_waits");
    let mut slots = folder.slots();
    for count in 0..20 {
        slots.save_in_background("a", &coins(count), &at("cave"));
    }
    drop(slots);
    assert_eq!(coins_in(&folder.slots(), "a"), 19);
}

#[test]
fn a_failure_reaches_the_game_in_its_turn_and_stops_nothing() {
    let folder = Folder::new("a_failure_reaches");
    let mut slots = folder.slots();
    fs::create_dir_all(folder.join("blocked.save.tmp")).unwrap();

    slots.save_in_background("a", &coins(1), &at("cave"));
    slots.save_in_background("blocked", &coins(1), &at("cave"));
    slots.save_in_background("not/a/name", &coins(1), &at("cave"));
    slots.save_in_background("a", &coins(2), &at("cave"));

    let finished = all_finished(&slots);
    let [first, blocked, unnamed, last] = &finished[..] else {
        panic!("{finished:?}");
    };
    assert!(first.result.is_ok() && last.result.is_ok());
    assert_eq!(blocked.slot, "blocked");
    assert!(matches!(blocked.result, Err(SaveError::Files { .. })));
    assert_eq!(unnamed.slot, "not/a/name");
    assert!(matches!(unnamed.result, Err(SaveError::BadSlotName(_))));
    assert_eq!(coins_in(&slots, "a"), 2);
}
