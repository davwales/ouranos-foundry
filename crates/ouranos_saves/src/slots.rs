use core::marker::PhantomData;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::data::to_json;
use crate::files::{Header, SlotFiles, slots_in};
use crate::writer::{PreparedSave, Writer};
use crate::{SaveData, SaveError};

/// The save slots in one folder. `M` is what the game wants to show about a save in a load menu.
///
/// Have one per folder. Dropping it, as when the game quits, waits for the saves in the
/// background.
#[derive(Debug)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct SaveSlots<M: Send + Sync + 'static = ()> {
    folder: PathBuf,
    version: u32,
    writer: Writer,
    metadata: PhantomData<fn() -> M>,
}

/// What is known about a save without reading all of it.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveHeader<M> {
    /// The game's data version when it was saved.
    pub version: u32,
    /// Seconds since 1970 in UTC, by the clock of the player's computer. That clock may be wrong,
    /// so this can be in the future, or negative.
    pub saved_at: i64,
    /// What the game said about it. `None` if an older version of the game said it in a shape
    /// that `M` can't read. The save itself may be fine.
    pub metadata: Option<M>,
    /// This is the save before the last one, because the last one can't be read. Tell the player.
    pub from_backup: bool,
}

/// A save as it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedSave<M> {
    /// Its version, time and metadata, and whether it is the backup.
    pub header: SaveHeader<M>,
    /// What was saved. If `header.version` is older than the game's, change it to today's shape
    /// before you use it.
    pub data: SaveData,
}

/// How a save in the background went.
#[derive(Debug)]
pub struct FinishedSave {
    /// The slot it was for.
    pub slot: String,
    /// Whether it is on the disk.
    pub result: Result<(), SaveError>,
}

impl<M: Serialize + DeserializeOwned + Send + Sync + 'static> SaveSlots<M> {
    /// Names the folder, which is created with the first save. `version` is the game's own: raise
    /// it when the shape of the saved data changes.
    #[must_use]
    pub fn new(folder: impl Into<PathBuf>, version: u32) -> Self {
        Self {
            folder: folder.into(),
            version,
            writer: Writer::default(),
            metadata: PhantomData,
        }
    }

    /// Saves, and returns once it is safely on the disk, which can take longer than a frame.
    ///
    /// # Errors
    ///
    /// When the slot has a bad name, the metadata doesn't fit in JSON, or the system refuses. The
    /// slot then holds what it held before.
    pub fn save(&mut self, slot: &str, data: &SaveData, metadata: &M) -> Result<(), SaveError> {
        let save = self.prepare(slot, data, metadata)?;
        self.writer.wait();
        save.write()
    }

    /// Saves the data as it is now, and lets the game go on while it is written.
    /// [`finished`](Self::finished) says how it went, whatever went wrong.
    pub fn save_in_background(&mut self, slot: &str, data: &SaveData, metadata: &M) {
        let save = self.prepare(slot, data, metadata);
        self.writer.push(slot.to_owned(), save);
    }

    /// The saves in the background that are done since you last asked, in the order they were
    /// asked for. Never waits. Ask every frame.
    #[must_use]
    pub fn finished(&self) -> Vec<FinishedSave> {
        self.writer.take_finished()
    }

    /// Reads a slot, or its backup if the save is damaged.
    ///
    /// # Errors
    ///
    /// When the slot is empty, a newer version of the game saved it, or the save and its backup
    /// can't be read.
    pub fn load(&self, slot: &str) -> Result<LoadedSave<M>, SaveError> {
        let files = self.files(slot)?;
        let ((header, data), from_backup) = files.read()?;
        if header.version > self.version {
            return Err(SaveError::Newer(slot.to_owned()));
        }
        Ok(LoadedSave {
            header: SaveHeader::new(&header, from_backup),
            data,
        })
    }

    /// What a load menu shows of a slot. Reads only the start of the file, so damage further down
    /// shows when it is loaded, and a save from a newer version has a header like any other.
    ///
    /// # Errors
    ///
    /// When the slot is empty, or its save and its backup can't be read.
    pub fn header(&self, slot: &str) -> Result<SaveHeader<M>, SaveError> {
        let (header, from_backup) = self.files(slot)?.read_header()?;
        Ok(SaveHeader::new(&header, from_backup))
    }

    /// The slots that hold something, damaged or not, in alphabetical order.
    ///
    /// # Errors
    ///
    /// When the folder can't be read. One that doesn't exist yet has no slots.
    pub fn slots(&self) -> Result<Vec<String>, SaveError> {
        self.writer.wait();
        slots_in(&self.folder)
    }

    /// Empties a slot, its backup too. Returns whether it held anything.
    ///
    /// # Errors
    ///
    /// When the slot has a bad name, or the system refuses.
    pub fn delete(&mut self, slot: &str) -> Result<bool, SaveError> {
        self.files(slot)?.delete()
    }

    fn prepare(
        &self,
        slot: &str,
        data: &SaveData,
        metadata: &M,
    ) -> Result<PreparedSave, SaveError> {
        let files = SlotFiles::new(&self.folder, slot)?;
        let metadata = to_json("metadata", metadata)?;
        let header = Header::new(
            self.version,
            seconds_since_1970(SystemTime::now()),
            metadata,
        );
        let bytes = files.encode(&header, data)?;
        Ok(PreparedSave { files, bytes })
    }

    /// The files of a slot, once no save in the background can change them.
    fn files(&self, slot: &str) -> Result<SlotFiles, SaveError> {
        let files = SlotFiles::new(&self.folder, slot)?;
        self.writer.wait();
        Ok(files)
    }
}

impl<M: DeserializeOwned> SaveHeader<M> {
    fn new(header: &Header, from_backup: bool) -> Self {
        Self {
            version: header.version,
            saved_at: header.saved_at,
            metadata: serde_json::from_str(header.metadata.get()).ok(),
            from_backup,
        }
    }
}

/// Negative before 1970, which is where some computers start when their battery is empty.
fn seconds_since_1970(time: SystemTime) -> i64 {
    let seconds = |time: Duration| i64::try_from(time.as_secs()).unwrap_or(i64::MAX);
    match time.duration_since(UNIX_EPOCH) {
        Ok(since) => seconds(since),
        Err(until) => -seconds(until.duration()),
    }
}

// Not in `tests/`, because a test can't set the clock.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_before_1970_gives_a_negative_time() {
        let day = Duration::from_secs(86_400);
        assert_eq!(seconds_since_1970(UNIX_EPOCH + day), 86_400);
        assert_eq!(seconds_since_1970(UNIX_EPOCH - day), -86_400);
    }
}
