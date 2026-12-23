use core::fmt;
use std::error::Error;
use std::io;
use std::path::PathBuf;

/// Why something couldn't be saved or loaded. Whatever it is, the files are as they were.
#[derive(Debug)]
pub enum SaveError {
    /// Nothing is saved in this slot.
    Empty(String),
    /// Neither the save in this slot nor its backup can be read.
    Damaged {
        /// The slot.
        slot: String,
        /// What is wrong with the save, or with the backup if that is all there is.
        problem: serde_json::Error,
    },
    /// A newer version of the game saved this slot. Its data may mean something else there.
    Newer(String),
    /// The name can't be a file name on every system. See the README for the rule.
    BadSlotName(String),
    /// A value wouldn't be the same after loading, or isn't what it is read as.
    Value {
        /// Its key, or `metadata`.
        key: String,
        /// What is wrong with it.
        problem: serde_json::Error,
    },
    /// The system refused: the disk is full, the folder can't be written, and so on.
    Files {
        /// The file or folder.
        path: PathBuf,
        /// What the system says.
        problem: io::Error,
    },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty(slot) => write!(f, "slot {slot:?} is empty"),
            Self::Damaged { slot, problem } => write!(f, "slot {slot:?} is damaged: {problem}"),
            Self::Newer(slot) => {
                write!(f, "slot {slot:?} was saved by a newer version of the game")
            }
            Self::BadSlotName(slot) => write!(
                f,
                "a slot can't be called {slot:?}: use a-z, 0-9, - and _, 64 at most"
            ),
            Self::Value { key, problem } => write!(f, "the value {key:?} doesn't fit: {problem}"),
            Self::Files { path, problem } => write!(f, "{}: {problem}", path.display()),
        }
    }
}

impl Error for SaveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Damaged { problem, .. } | Self::Value { problem, .. } => Some(problem),
            Self::Files { problem, .. } => Some(problem),
            Self::Empty(_) | Self::Newer(_) | Self::BadSlotName(_) => None,
        }
    }
}
