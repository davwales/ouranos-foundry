//! The files of a slot: what is in them, and how they are replaced without a moment in which a
//! crash loses anything.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::{SaveData, SaveError};

/// Goes up when the layout of the file changes, whatever the game puts in it.
const FORMAT: u32 = 1;

const SAVE: &str = "save";
const BACKUP: &str = "save.bak";
const NEW_SAVE: &str = "save.tmp";
const NEW_BACKUP: &str = "save.bak.tmp";

/// The first line of a file, and all that a load menu reads. The second line is the data.
#[derive(Serialize, Deserialize)]
pub(crate) struct Header {
    format: u32,
    pub version: u32,
    pub saved_at: i64,
    pub metadata: Box<RawValue>,
}

impl Header {
    pub fn new(version: u32, saved_at: i64, metadata: Box<RawValue>) -> Self {
        Self {
            format: FORMAT,
            version,
            saved_at,
            metadata,
        }
    }
}

/// Why a file is of no use.
enum Unreadable {
    Missing,
    Refused(io::Error),
    Damaged(serde_json::Error),
    Newer,
}

impl From<io::Error> for Unreadable {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::NotFound => Self::Missing,
            _ => Self::Refused(error),
        }
    }
}

impl From<serde_json::Error> for Unreadable {
    fn from(error: serde_json::Error) -> Self {
        Self::Damaged(error)
    }
}

/// Where one slot is kept.
#[derive(Debug)]
pub(crate) struct SlotFiles {
    folder: PathBuf,
    slot: String,
}

impl SlotFiles {
    pub fn new(folder: &Path, slot: &str) -> Result<Self, SaveError> {
        if !is_slot_name(slot) {
            return Err(SaveError::BadSlotName(slot.to_owned()));
        }
        Ok(Self {
            folder: folder.to_owned(),
            slot: slot.to_owned(),
        })
    }

    /// The header, and whether it is the backup's.
    pub fn read_header(&self) -> Result<(Header, bool), SaveError> {
        self.read_either(|path| {
            let mut line = Vec::new();
            BufReader::new(File::open(path)?).read_until(b'\n', &mut line)?;
            parse_header(&line)
        })
    }

    /// The whole save, and whether it is the backup.
    pub fn read(&self) -> Result<((Header, SaveData), bool), SaveError> {
        self.read_either(|path| parse(&fs::read(path)?))
    }

    /// What to [`write`](Self::write).
    pub fn encode(&self, header: &Header, data: &SaveData) -> Result<Vec<u8>, SaveError> {
        encode(header, data).map_err(|problem| self.refused(problem))
    }

    /// Replaces the save, and makes the one before it the backup. If it fails, or the computer
    /// goes down at any point, the slot still holds a whole save: the old one or the new one.
    pub fn write(&self, bytes: &[u8]) -> Result<(), SaveError> {
        self.swap_in(bytes).map_err(|problem| {
            // Only tidying up. The next save writes over them anyway.
            let _ = fs::remove_file(self.path(NEW_SAVE));
            let _ = fs::remove_file(self.path(NEW_BACKUP));
            self.refused(problem)
        })
    }

    fn swap_in(&self, bytes: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        write_to_disk(&self.path(NEW_SAVE), bytes)?;

        // A damaged save must not take the place of a good backup. And the backup is a copy,
        // because moving the save away would leave a moment without one.
        if let Ok(old) = fs::read(self.path(SAVE))
            && !matches!(parse(&old), Err(Unreadable::Damaged(_)))
        {
            write_to_disk(&self.path(NEW_BACKUP), &old)?;
            replace(&self.path(NEW_BACKUP), &self.path(BACKUP))?;
        }

        replace(&self.path(NEW_SAVE), &self.path(SAVE))?;
        self.flush_folder();
        Ok(())
    }

    /// Whether there was a save to delete.
    pub fn delete(&self) -> Result<bool, SaveError> {
        let mut found = false;
        // The save goes last: a crash halfway must not bring back the backup in its place.
        for extension in [NEW_BACKUP, NEW_SAVE, BACKUP, SAVE] {
            match fs::remove_file(self.path(extension)) {
                Ok(()) => found |= matches!(extension, BACKUP | SAVE),
                Err(problem) if problem.kind() == ErrorKind::NotFound => {}
                Err(problem) => return Err(self.refused(problem)),
            }
        }
        self.flush_folder();
        Ok(found)
    }

    fn read_either<T>(
        &self,
        read: impl Fn(&Path) -> Result<T, Unreadable>,
    ) -> Result<(T, bool), SaveError> {
        let problem = match read(&self.path(SAVE)) {
            Ok(found) => return Ok((found, false)),
            // Not damage: the backup would only hide it.
            Err(Unreadable::Newer) => return Err(SaveError::Newer(self.slot.clone())),
            Err(problem) => problem,
        };
        let problem = match (read(&self.path(BACKUP)), problem) {
            (Ok(found), _) => return Ok((found, true)),
            (Err(backup), Unreadable::Missing) => backup,
            (Err(_), problem) => problem,
        };
        Err(match problem {
            Unreadable::Missing => SaveError::Empty(self.slot.clone()),
            Unreadable::Newer => SaveError::Newer(self.slot.clone()),
            Unreadable::Refused(problem) => self.refused(problem),
            Unreadable::Damaged(problem) => SaveError::Damaged {
                slot: self.slot.clone(),
                problem,
            },
        })
    }

    fn path(&self, extension: &str) -> PathBuf {
        self.folder.join(format!("{}.{extension}", self.slot))
    }

    fn refused(&self, problem: io::Error) -> SaveError {
        SaveError::Files {
            path: self.path(SAVE),
            problem,
        }
    }

    /// Without this, a power cut can undo a rename that has already returned. Windows has no such
    /// call and needs none. An error is no reason to report a failed save: the save is in place.
    fn flush_folder(&self) {
        if cfg!(unix) {
            let _ = File::open(&self.folder).and_then(|folder| folder.sync_all());
        }
    }
}

/// The names of the slots in a folder, in alphabetical order. None if there is no folder yet.
pub(crate) fn slots_in(folder: &Path) -> Result<Vec<String>, SaveError> {
    let list = || -> io::Result<Vec<String>> {
        let mut slots = Vec::new();
        for entry in fs::read_dir(folder)? {
            let name = entry?.file_name();
            let slot = name.to_str().and_then(|name| {
                // The save may be missing or lost while its backup is still good.
                name.strip_suffix(".save")
                    .or_else(|| name.strip_suffix(".save.bak"))
            });
            slots.extend(slot.filter(|slot| is_slot_name(slot)).map(str::to_owned));
        }
        slots.sort_unstable();
        slots.dedup();
        Ok(slots)
    };
    match list() {
        Err(problem) if problem.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        listed => listed.map_err(|problem| SaveError::Files {
            path: folder.to_owned(),
            problem,
        }),
    }
}

fn encode(header: &Header, data: &SaveData) -> io::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(header)?;
    bytes.push(b'\n');
    serde_json::to_writer(&mut bytes, &data.entries)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn parse(bytes: &[u8]) -> Result<(Header, SaveData), Unreadable> {
    let end = bytes.iter().position(|byte| *byte == b'\n');
    let (line, rest) = bytes.split_at(end.unwrap_or(bytes.len()));
    let header = parse_header(line)?;
    let entries: BTreeMap<_, _> = serde_json::from_slice(rest)?;
    Ok((header, SaveData { entries }))
}

fn parse_header(line: &[u8]) -> Result<Header, Unreadable> {
    /// All that every format has in common.
    #[derive(Deserialize)]
    struct Format {
        format: u32,
    }

    if serde_json::from_slice::<Format>(line)?.format > FORMAT {
        return Err(Unreadable::Newer);
    }
    Ok(serde_json::from_slice(line)?)
}

/// Returns once the bytes are on the disk itself, not just on their way.
fn write_to_disk(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Renames over what is there, in one step. On Windows that fails while another program, often a
/// virus scanner or a cloud sync, has the file open. They are done in a moment, so try again.
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries_left = if cfg!(windows) { 20 } else { 0 };
    loop {
        match fs::rename(from, to) {
            Err(_) if tries_left > 0 => tries_left -= 1,
            result => return result,
        }
        thread::sleep(Duration::from_millis(25));
    }
}

/// Strict enough for every system. Capitals are out because Windows and macOS would take `A` and
/// `a` for one file, and saving one would overwrite the other.
fn is_slot_name(name: &str) -> bool {
    let is_allowed = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_');
    // Windows gives these to devices, whatever extension follows.
    let is_device = matches!(name, "con" | "prn" | "aux" | "nul")
        || (name.len() == 4
            && (name.starts_with("com") || name.starts_with("lpt"))
            && name.ends_with(|last: char| last.is_ascii_digit()));
    (1..=64).contains(&name.len()) && name.bytes().all(is_allowed) && !is_device
}
