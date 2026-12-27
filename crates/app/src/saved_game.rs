//! Saved games as files: what they hold beside the world, where quicksaves
//! lie and which one comes next. See `docs/architecture/saved-games.md`.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use redlink_resources::{LumpName, ResourceError, ResourceStore};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::warn;

use crate::config::ConfigFile;
use crate::session::SavedPlay;

/// The layout of the file. Any change to the saved types needs another number.
const FORMAT: u32 = 3;

/// The most quicksave slots a player can choose.
pub(crate) const MAX_QUICKSAVE_SLOTS: u8 = 99;

/// Why a saved game could not be written or read.
#[derive(Debug, Error)]
pub(crate) enum SavedGameError {
    #[error(transparent)]
    File(#[from] io::Error),
    /// Source: the version check in `G_DoLoadGame`.
    #[error("the save has format {0}, and this version reads {FORMAT}")]
    OtherFormat(u32),
    #[error("the save is damaged: {0}")]
    Damaged(#[source] serde_json::Error),
    #[error(transparent)]
    Map(#[from] ResourceError),
}

/// A level in progress, and what it takes to load its map again.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct SavedGame {
    format: u32,
    /// When it was saved, in milliseconds since the Unix epoch.
    saved_at: u64,
    pub(crate) map: SavedMap,
    pub(crate) play: SavedPlay,
}

/// The map a game was saved on and the WADs and patches mounted then.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct SavedMap {
    pub(crate) name: LumpName,
    checksum: String,
    pub(crate) wads: Vec<SavedWad>,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct SavedWad {
    pub(crate) file_name: String,
    md5: String,
}

/// How the mounted WADs compare with those of a save.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MapMatch {
    Same,
    /// The map is the same, but other WADs are mounted.
    OtherWads,
    OtherMap,
}

/// The first fields of every save, whatever its format.
#[derive(Deserialize)]
struct Header {
    format: u32,
    #[serde(default)]
    saved_at: u64,
    map: Option<HeaderMap>,
}

#[derive(Deserialize)]
struct HeaderMap {
    name: LumpName,
}

/// What a question calls a save: its map and its age.
fn describe(map: LumpName, saved_at: u64) -> String {
    let minutes = now().saturating_sub(saved_at) / 60_000;
    let age = match minutes {
        0 => "just now".to_owned(),
        1..60 => format!("{minutes} min ago"),
        60..1440 => format!("{} h ago", minutes / 60),
        1440..2880 => "1 day ago".to_owned(),
        _ => format!("{} days ago", minutes / 1440),
    };
    format!("{map}, {age}")
}

/// Milliseconds since the Unix epoch.
fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |time| time.as_millis() as u64)
}

impl SavedMap {
    /// Identifies the map `name` and the WADs mounted in `resources`.
    pub(crate) fn identify(
        resources: &ResourceStore,
        name: LumpName,
    ) -> Result<Self, ResourceError> {
        let id =
            resources.find_map(name).ok_or(ResourceError::MissingMap(name))?;
        let wads = resources
            .mounted_wads()
            .chain(resources.mounted_patches())
            .map(|wad| SavedWad {
                file_name: wad.file_name.to_owned(),
                md5: wad.md5.to_owned(),
            })
            .collect();
        let checksum = resources.decode_map(id)?.checksum();
        Ok(Self { name, checksum, wads })
    }

    /// The WADs' names, few and short enough to list on the screen.
    pub(crate) fn wad_names(&self) -> Vec<String> {
        const LISTED: usize = 6;
        const LENGTH: usize = 30;
        let mut names: Vec<String> = self
            .wads
            .iter()
            .take(LISTED)
            .map(|wad| wad.file_name.chars().take(LENGTH).collect())
            .collect();
        let more = self.wads.len().saturating_sub(LISTED);
        if more > 0 {
            names.push(format!("and {more} more"));
        }
        names
    }

    /// Compares this map and its WADs with those in `resources`.
    pub(crate) fn compare(&self, resources: &ResourceStore) -> MapMatch {
        match Self::identify(resources, self.name) {
            Ok(mounted) if mounted.checksum != self.checksum => {
                MapMatch::OtherMap
            }
            Ok(mounted) if mounted.wads != self.wads => MapMatch::OtherWads,
            Ok(_) => MapMatch::Same,
            Err(_) => MapMatch::OtherMap,
        }
    }
}

impl SavedGame {
    /// A save of `play` on `map`, made now.
    pub(crate) fn new(map: SavedMap, play: SavedPlay) -> Self {
        Self { format: FORMAT, saved_at: now(), map, play }
    }

    /// The map and the age, as in `MAP07, 5 min ago`.
    pub(crate) fn description(&self) -> String {
        describe(self.map.name, self.saved_at)
    }

    pub(crate) fn read(path: &Path) -> Result<Self, SavedGameError> {
        Self::parse(&std::fs::read(path)?)
    }

    fn parse(file: &[u8]) -> Result<Self, SavedGameError> {
        let header: Header =
            serde_json::from_slice(file).map_err(SavedGameError::Damaged)?;
        if header.format != FORMAT {
            return Err(SavedGameError::OtherFormat(header.format));
        }
        serde_json::from_slice(file).map_err(SavedGameError::Damaged)
    }

    /// Writes the file whole, so that a failure keeps the one before.
    fn write(&self, path: &Path) -> Result<(), SavedGameError> {
        let file = serde_json::to_vec(self).map_err(io::Error::from)?;
        let partial = path.with_extension("json.partial");
        std::fs::write(&partial, file)?;
        Ok(std::fs::rename(&partial, path)?)
    }
}

/// The folder saved games are kept in.
#[derive(Clone, Debug)]
pub(crate) struct SaveFolder {
    path: PathBuf,
}

impl SaveFolder {
    /// `save_dir` when given, else `saves` beside the configuration file.
    pub(crate) fn locate(
        save_dir: Option<PathBuf>,
        config: Option<&ConfigFile>,
    ) -> Option<Self> {
        save_dir
            .or_else(|| Some(config?.path().parent()?.join("saves")))
            .map(|path| Self { path })
    }

    /// Writes `game` to a free one of the first `slots` quicksave slots, or
    /// over the oldest quicksave in them.
    pub(crate) fn quicksave(
        &self,
        game: &SavedGame,
        slots: u8,
    ) -> Result<(), SavedGameError> {
        std::fs::create_dir_all(&self.path)?;
        game.write(&self.next_path(slots))
    }

    /// What the quicksave holds that the next one replaces, if any.
    pub(crate) fn replaced_quicksave(&self, slots: u8) -> Option<String> {
        let path = self.next_path(slots);
        if !path.exists() {
            return None;
        }
        let described = read_header(&path).and_then(|header| {
            Some(describe(header.map?.name, header.saved_at))
        });
        described.or_else(|| Some(path.file_name()?.display().to_string()))
    }

    fn next_path(&self, slots: u8) -> PathBuf {
        let paths = || (0..slots.max(1)).map(|slot| self.quicksave_path(slot));
        paths()
            .find(|path| !path.exists())
            .or_else(|| paths().min_by_key(|path| saved_at(path)))
            .unwrap_or_else(|| self.quicksave_path(0))
    }

    /// The newest quicksave, also from slots no longer in use.
    pub(crate) fn newest_quicksave(&self) -> Option<PathBuf> {
        (0..MAX_QUICKSAVE_SLOTS)
            .map(|slot| self.quicksave_path(slot))
            .filter(|path| path.exists())
            .max_by_key(|path| saved_at(path))
    }

    fn quicksave_path(&self, slot: u8) -> PathBuf {
        self.path.join(format!("quicksave{slot}.json"))
    }
}

/// When the save at `path` was made, or 0, the oldest, if that is unreadable.
fn saved_at(path: &Path) -> u64 {
    read_header(path).map_or(0, |header| header.saved_at)
}

/// The header of the save at `path`, or `None` if that is unreadable.
fn read_header(path: &Path) -> Option<Header> {
    let header =
        std::fs::read(path).map_err(SavedGameError::File).and_then(|file| {
            serde_json::from_slice::<Header>(&file)
                .map_err(SavedGameError::Damaged)
        });
    header
        .inspect_err(|error| {
            warn!(path = %path.display(), %error, "could not read a quicksave");
        })
        .ok()
}

#[cfg(test)]
mod tests;
