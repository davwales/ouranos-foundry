//! Slots on the disk: what a crash, damage, an update or a full disk does to them.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use ouranos_saves::{SaveData, SaveError, SaveSlots};
use serde::{Deserialize, Serialize};

mod common;
use common::{Folder, VERSION, at, coins, coins_in};

/// A slot called `a` that was saved with 1 coin and then with 2, so it has a backup.
fn saved_twice(test: &str) -> (Folder, common::SaveSlots) {
    let folder = Folder::new(test);
    let mut slots = folder.slots();
    slots.save("a", &coins(1), &at("cave")).unwrap();
    slots.save("a", &coins(2), &at("town")).unwrap();
    (folder, slots)
}

#[test]
fn a_slot_gives_back_what_was_saved_in_it() {
    let folder = Folder::new("a_slot_gives_back");
    let mut slots = folder.slots();
    let before = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    slots.save("a", &coins(5), &at("cave")).unwrap();

    let loaded = folder.slots().load("a").unwrap();

    assert_eq!(loaded.data, coins(5));
    assert_eq!(loaded.header.version, VERSION);
    assert_eq!(loaded.header.metadata, Some(at("cave")));
    assert!(!loaded.header.from_backup);
    let saved_after = loaded.header.saved_at - i64::try_from(before.as_secs()).unwrap();
    assert!((0..60).contains(&saved_after));
}

#[test]
fn an_empty_slot_is_not_a_damaged_one() {
    let folder = Folder::new("an_empty_slot");
    let mut slots = folder.slots();
    assert!(matches!(slots.load("a"), Err(SaveError::Empty(slot)) if slot == "a"));
    assert!(matches!(slots.header("a"), Err(SaveError::Empty(_))));
    assert_eq!(slots.slots().unwrap(), [""; 0]);
    assert!(!slots.delete("a").unwrap());
    assert!(!folder.exists(), "asking must not create the folder");
}

#[test]
fn slots_are_listed_in_order_without_their_backups_or_other_files() {
    let folder = Folder::new("slots_are_listed");
    let mut slots = folder.slots();
    for slot in ["b", "a", "b"] {
        slots.save(slot, &coins(1), &at("cave")).unwrap();
    }
    for stranger in [
        "notes.txt",
        "Copy of a.save",
        "c.save.tmp",
        "c.save.bak.tmp",
    ] {
        fs::write(folder.join(stranger), "").unwrap();
    }
    assert_eq!(slots.slots().unwrap(), ["a", "b"]);
}

#[test]
fn deleting_a_slot_deletes_its_backup_too() {
    let (folder, mut slots) = saved_twice("deleting_a_slot");
    fs::write(folder.join("a.save.tmp"), "left by a crash").unwrap();
    slots.save("b", &coins(3), &at("cave")).unwrap();

    assert!(slots.delete("a").unwrap());

    assert!(matches!(slots.load("a"), Err(SaveError::Empty(_))));
    assert_eq!(folder.files(), ["b.save"]);
    assert!(!slots.delete("a").unwrap());
}

#[test]
fn a_header_is_read_without_the_rest() {
    let (folder, slots) = saved_twice("a_header_is_read");
    let whole = fs::read_to_string(folder.join("a.save")).unwrap();
    let first_line = whole.lines().next().unwrap();
    fs::write(folder.join("a.save"), format!("{first_line}\nnot JSON")).unwrap();

    let header = slots.header("a").unwrap();
    assert_eq!(header.metadata, Some(at("town")));
    assert!(!header.from_backup);

    let loaded = slots.load("a").unwrap();
    assert_eq!(loaded.header.metadata, Some(at("cave")));
    assert!(loaded.header.from_backup);
}

#[test]
fn a_save_cut_short_anywhere_gives_the_backup() {
    let (folder, slots) = saved_twice("a_save_cut_short");
    let whole = fs::read(folder.join("a.save")).unwrap();

    // Without its last line break it is still whole.
    for length in 0..whole.len() - 1 {
        fs::write(folder.join("a.save"), &whole[..length]).unwrap();
        let loaded = slots.load("a").unwrap();
        assert!(loaded.header.from_backup, "cut to {length} bytes");
        assert_eq!(loaded.data, coins(1));
        assert_eq!(slots.slots().unwrap(), ["a"]);
    }
}

#[test]
fn garbage_gives_the_backup() {
    let (folder, slots) = saved_twice("garbage");
    let whole = fs::read(folder.join("a.save")).unwrap();
    let mut zero_inside = whole.clone();
    zero_inside[whole.len() - 6] = 0;
    let twice = [whole.clone(), whole.clone()].concat();
    let zeros = vec![0; whole.len()];
    let not_text = vec![0xFF; 64];

    for garbage in [
        zero_inside,
        twice,
        zeros,
        not_text,
        b"\n\n".to_vec(),
        vec![],
    ] {
        fs::write(folder.join("a.save"), garbage).unwrap();
        let loaded = slots.load("a").unwrap();
        assert!(loaded.header.from_backup);
        assert_eq!(loaded.data, coins(1));
    }
    let header = slots.header("a").unwrap();
    assert!(header.from_backup);
    assert_eq!(header.metadata, Some(at("cave")));
}

#[test]
fn a_backup_alone_is_still_a_slot() {
    let (folder, slots) = saved_twice("a_backup_alone");
    fs::remove_file(folder.join("a.save")).unwrap();
    assert_eq!(slots.slots().unwrap(), ["a"]);
    assert!(slots.header("a").unwrap().from_backup);
    assert_eq!(coins_in(&slots, "a"), 1);
}

#[test]
fn a_slot_with_nothing_readable_is_damaged_until_it_is_saved_again() {
    let (folder, mut slots) = saved_twice("a_slot_with_nothing_readable");
    fs::write(folder.join("a.save"), "garbage").unwrap();
    fs::write(folder.join("a.save.bak"), "garbage").unwrap();

    assert!(matches!(slots.load("a"), Err(SaveError::Damaged { slot, .. }) if slot == "a"));
    assert!(matches!(slots.header("a"), Err(SaveError::Damaged { .. })));
    assert_eq!(slots.slots().unwrap(), ["a"]);

    fs::remove_file(folder.join("a.save")).unwrap();
    assert!(matches!(slots.load("a"), Err(SaveError::Damaged { .. })));

    slots.save("a", &coins(3), &at("cave")).unwrap();
    assert_eq!(coins_in(&slots, "a"), 3);
    assert!(!slots.load("a").unwrap().header.from_backup);
}

#[test]
fn a_damaged_save_never_replaces_a_good_backup() {
    let (folder, mut slots) = saved_twice("a_damaged_save");
    fs::write(folder.join("a.save"), "garbage").unwrap();

    slots.save("a", &coins(3), &at("cave")).unwrap();
    assert_eq!(coins_in(&slots, "a"), 3);

    fs::write(folder.join("a.save"), "garbage").unwrap();
    assert_eq!(coins_in(&slots, "a"), 1);
}

#[test]
fn a_save_is_swapped_in_and_never_written_into() {
    let (folder, mut slots) = saved_twice("a_save_is_swapped_in");
    let old = fs::read(folder.join("a.save")).unwrap();
    // A second name for the same file. It would change if the file itself were written to.
    fs::hard_link(folder.join("a.save"), folder.join("old")).unwrap();

    slots.save("a", &coins(3), &at("cave")).unwrap();

    assert_eq!(fs::read(folder.join("old")).unwrap(), old);
    assert_eq!(fs::read(folder.join("a.save.bak")).unwrap(), old);
    assert_eq!(folder.files(), ["a.save", "a.save.bak", "old"]);
}

#[test]
fn what_a_crash_left_behind_is_ignored_and_overwritten() {
    let (folder, mut slots) = saved_twice("what_a_crash_left");
    let whole = fs::read(folder.join("a.save")).unwrap();
    fs::write(folder.join("a.save.tmp"), &whole[..20]).unwrap();
    fs::write(folder.join("a.save.bak.tmp"), &whole[..20]).unwrap();

    assert_eq!(coins_in(&slots, "a"), 2);
    assert_eq!(slots.slots().unwrap(), ["a"]);

    slots.save("a", &coins(3), &at("cave")).unwrap();
    assert_eq!(coins_in(&slots, "a"), 3);
    assert_eq!(folder.files(), ["a.save", "a.save.bak"]);
}

#[test]
fn a_failed_save_leaves_everything_as_it_was() {
    // A folder in the place of a file stops the save there, whoever runs the test.
    for (test, blocked) in [
        ("failed_early", "a.save.tmp"),
        ("failed_late", "a.save.bak"),
    ] {
        let folder = Folder::new(test);
        let mut slots = folder.slots();
        slots.save("a", &coins(1), &at("cave")).unwrap();
        fs::create_dir_all(folder.join(blocked).join("full")).unwrap();
        let before = folder.files();

        let error = slots.save("a", &coins(2), &at("town")).unwrap_err();

        assert!(matches!(error, SaveError::Files { .. }), "{error}");
        assert_eq!(folder.files(), before);
        let loaded = slots.load("a").unwrap();
        assert_eq!(loaded.data, coins(1));
        assert!(!loaded.header.from_backup);
    }
}

#[test]
fn a_folder_that_cannot_be_created_is_an_error() {
    let folder = Folder::new("a_folder_that_cannot");
    fs::write(&*folder, "a file where the folder should be").unwrap();
    let mut slots = SaveSlots::<()>::new(folder.join("saves"), VERSION);

    let error = slots.save("a", &coins(1), &()).unwrap_err();
    assert!(matches!(error, SaveError::Files { .. }));
    assert!(error.to_string().contains("a.save"), "{error}");

    let slots = SaveSlots::<()>::new(&*folder, VERSION);
    assert!(matches!(slots.slots(), Err(SaveError::Files { .. })));
    fs::remove_file(&*folder).unwrap();
}

#[test]
fn a_slot_name_is_a_file_name_on_every_system() {
    let folder = Folder::new("a_slot_name");
    let mut slots = folder.slots();
    let long = "x".repeat(65);
    for bad in [
        "", ".", "..", ".hidden", "a.b", "a/b", "../a", "a\\b", "c:a", "a b", "a ", "A", "é",
        "a\0", "a\n", "*", "con", "nul", "com1", "lpt9", &long,
    ] {
        let is_bad_name = |error| matches!(error, SaveError::BadSlotName(name) if name == bad);
        assert!(
            is_bad_name(slots.save(bad, &coins(1), &at("cave")).unwrap_err()),
            "{bad:?}"
        );
        assert!(is_bad_name(slots.load(bad).unwrap_err()), "{bad:?}");
        assert!(is_bad_name(slots.header(bad).unwrap_err()), "{bad:?}");
        assert!(is_bad_name(slots.delete(bad).unwrap_err()), "{bad:?}");
    }
    for good in [
        "1",
        "slot-1",
        "quick_save",
        "-",
        "console",
        "com",
        "com12",
        &long[1..],
    ] {
        slots.save(good, &coins(1), &at("cave")).unwrap();
        assert_eq!(coins_in(&slots, good), 1);
    }
}

#[test]
fn a_save_from_a_newer_version_is_an_error_that_says_so() {
    let (folder, mut slots) = saved_twice("a_newer_version");
    let mut old_game = common::SaveSlots::new(&*folder, VERSION - 1);

    let error = old_game.load("a").unwrap_err();
    assert!(matches!(error, SaveError::Newer(_)));
    assert!(error.to_string().contains("newer version"), "{error}");
    // Its header can be shown, and is what says how new.
    assert_eq!(old_game.header("a").unwrap().version, VERSION);

    // Saved over, it is the backup. It is just as new there.
    old_game.save("a", &coins(9), &at("cave")).unwrap();
    assert_eq!(coins_in(&old_game, "a"), 9);
    fs::write(folder.join("a.save"), "garbage").unwrap();
    assert!(matches!(old_game.load("a"), Err(SaveError::Newer(_))));
    assert_eq!(coins_in(&slots, "a"), 2);
    slots.save("a", &coins(3), &at("cave")).unwrap();
}

#[test]
fn a_newer_file_format_is_not_damage() {
    let (folder, mut slots) = saved_twice("a_newer_format");
    let newer = "{\"format\":2,\"anything\":\"else\"}\nin any shape";
    fs::write(folder.join("a.save"), newer).unwrap();

    assert!(matches!(slots.load("a"), Err(SaveError::Newer(_))));
    assert!(matches!(slots.header("a"), Err(SaveError::Newer(_))));

    slots.save("a", &coins(3), &at("cave")).unwrap();
    let backup = fs::read_to_string(folder.join("a.save.bak")).unwrap();
    assert_eq!(backup, newer);
}

#[test]
fn a_save_from_an_older_version_can_be_changed_step_by_step() {
    let folder = Folder::new("an_older_version");
    let mut first_game = common::SaveSlots::new(&*folder, 1);
    first_game.save("a", &coins(7), &at("cave")).unwrap();

    let mut loaded = folder.slots().load("a").unwrap();
    if loaded.header.version < 2 {
        let coins: u32 = loaded.data.get("coins").unwrap().unwrap();
        loaded.data.set("purse", &[coins, 0]).unwrap();
        loaded.data.remove("coins");
    }
    if loaded.header.version < 3 {
        let [gold, silver]: [u32; 2] = loaded.data.get("purse").unwrap().unwrap();
        loaded.data.set("purse", &(gold * 10 + silver)).unwrap();
    }

    let mut today = SaveData::default();
    today.set("purse", &70).unwrap();
    assert_eq!(loaded.data, today);
}

#[test]
fn metadata_in_an_old_shape_does_not_stop_a_save_from_loading() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Today {
        place: String,
        hours: f64,
    }

    let (folder, _) = saved_twice("metadata_in_an_old_shape");
    let slots = SaveSlots::<Today>::new(&*folder, VERSION);
    assert_eq!(slots.header("a").unwrap().metadata, None);
    let loaded = slots.load("a").unwrap();
    assert_eq!(loaded.data, coins(2));
    assert_eq!(loaded.header.metadata, None);
    assert!(!loaded.header.from_backup);
}

#[test]
fn metadata_that_could_not_be_read_again_is_refused() {
    let folder = Folder::new("metadata_that_could_not");
    let mut slots = SaveSlots::<f64>::new(&*folder, VERSION);
    let error = slots.save("a", &coins(1), &f64::NAN).unwrap_err();
    assert!(matches!(error, SaveError::Value { key, .. } if key == "metadata"));
    assert!(!folder.exists());
}

#[test]
fn a_time_before_1970_or_in_the_far_future_is_only_a_number() {
    let (folder, slots) = saved_twice("a_time_before_1970");
    for time in [-86_400, i64::MIN, i64::MAX] {
        let file = format!(
            "{{\"format\":1,\"version\":1,\"saved_at\":{time},\"metadata\":{{\"place\":\"cave\"}}}}\n{{}}\n"
        );
        fs::write(folder.join("a.save"), file).unwrap();
        let loaded = slots.load("a").unwrap();
        assert_eq!(loaded.header.saved_at, time);
        assert!(!loaded.header.from_backup);
    }
}
