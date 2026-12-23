use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::value::{RawValue, to_raw_value};

use crate::SaveError;

/// What is saved: values of the game's own types, each under a key.
///
/// Keep one for the whole game, and overwrite the entries of what is loaded right now. The others,
/// of a level the player isn't in, are carried along. The default is a new game.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct SaveData {
    // As text, so that copying it for a save in the background is cheap.
    pub(crate) entries: BTreeMap<String, Box<RawValue>>,
}

impl SaveData {
    /// Puts a value under a key, in place of what was there.
    ///
    /// # Errors
    ///
    /// When the value couldn't be loaded again. The entry then stays as it was.
    pub fn set<T: Serialize + DeserializeOwned>(
        &mut self,
        key: impl Into<String>,
        value: &T,
    ) -> Result<(), SaveError> {
        let key = key.into();
        let json = to_json(&key, value)?;
        self.entries.insert(key, json);
        Ok(())
    }

    /// The value under a key. `None` if there is none.
    ///
    /// # Errors
    ///
    /// When it can't be read as a `T`, because the type has changed since it was saved.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, SaveError> {
        let Some(json) = self.entries.get(key) else {
            return Ok(None);
        };
        serde_json::from_str(json.get())
            .map(Some)
            .map_err(|problem| SaveError::Value {
                key: key.to_owned(),
                problem,
            })
    }

    /// Forgets what is under a key. Returns whether there was anything.
    pub fn remove(&mut self, key: &str) -> bool {
        self.entries.remove(key).is_some()
    }

    /// Forgets everything, as for a new game.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Every key, in alphabetical order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}

impl PartialEq for SaveData {
    fn eq(&self, other: &Self) -> bool {
        self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .zip(&other.entries)
                .all(|(ours, theirs)| ours.0 == theirs.0 && ours.1.get() == theirs.1.get())
    }
}

/// Reads back what it wrote. NaN, infinity and very deep values are written without complaint and
/// can't be read, and that must show while the last good save is still there.
pub(crate) fn to_json<T: Serialize + DeserializeOwned>(
    key: &str,
    value: &T,
) -> Result<Box<RawValue>, SaveError> {
    to_raw_value(value)
        .and_then(|json| serde_json::from_str::<T>(json.get()).map(|_| json))
        .map_err(|problem| SaveError::Value {
            key: key.to_owned(),
            problem,
        })
}
