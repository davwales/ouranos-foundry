//! A folder and a game's types for the tests that write files.
#![allow(dead_code)]

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};

use ouranos_saves::SaveData;
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 3;

pub type SaveSlots = ouranos_saves::SaveSlots<Summary>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub place: String,
}

/// A folder for one test, which doesn't exist yet and is gone after the test.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(test: &str) -> Self {
        let name = format!("ouranos_saves-{}-{test}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        let _ = fs::remove_dir_all(&folder.0);
        folder
    }

    pub fn slots(&self) -> SaveSlots {
        SaveSlots::new(&self.0, VERSION)
    }

    /// The names of the files, in order.
    pub fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn coins(count: u32) -> SaveData {
    let mut data = SaveData::default();
    data.set("coins", &count).unwrap();
    data
}

pub fn coins_in(slots: &SaveSlots, slot: &str) -> u32 {
    let loaded = slots.load(slot).unwrap();
    loaded.data.get("coins").unwrap().unwrap()
}

pub fn at(place: &str) -> Summary {
    Summary {
        place: place.to_owned(),
    }
}
