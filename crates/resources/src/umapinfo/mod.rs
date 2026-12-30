//! What `UMAPINFO` lumps say about maps. Follows the specification that the
//! source ports share, revision 3.0:
//! <https://github.com/doom-cross-port-collab/umapinfo>.

use std::fmt;

use std::collections::BTreeSet;

use redlink_definitions::{Ending, FinaleDefinition, GameDefinitions, Setting};
use tracing::{info, warn};

use crate::{LumpName, MountId, ResourceStore};
use read::MapEntries;

mod read;
#[cfg(test)]
mod tests;

impl ResourceStore {
    /// The sky texture that `UMAPINFO` gives a map, its `skytexture`.
    /// Returns `None` if the map has the sky its name selects.
    ///
    /// The entry of the WAD mounted last counts as a whole, so without a
    /// sky it hides the one an earlier WAD gave.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    ///
    /// assert_eq!(ResourceStore::new().map_sky("MAP01"), None);
    /// ```
    #[must_use]
    pub fn map_sky(&self, marker: &str) -> Option<LumpName> {
        self.game_definitions().map_entry(marker)?.sky
    }

    /// The WAD whose entry for this map counts.
    pub(crate) fn map_entry_mount(&self, marker: &str) -> Option<MountId> {
        let map = LumpName::parse(marker).ok()?;
        self.mount_ids()
            .filter(|&mount| {
                self.own_text(mount, "UMAPINFO").is_some_and(|text| {
                    let read = MapEntries::read(&text);
                    read.entries.iter().any(|(it, _)| *it == map)
                })
            })
            .last()
    }

    /// The ending in the lump `name`, if a map's entry names it. All are read
    /// at once and stay in memory until the program ends, as the
    /// [definitions](Self::game_definitions) that name them do.
    fn own_ending(&self, name: LumpName) -> Option<&'static FinaleDefinition> {
        let read = || {
            let lumps = self.map_entry_lumps();
            let entries = lumps.iter().flat_map(|(_, it)| &it.entries);
            let names: BTreeSet<_> =
                entries.filter_map(|(_, entry)| entry.finale).collect();
            let endings = names.into_iter().filter_map(|name| {
                let ending: &_ = Box::leak(Box::new(self.finale(name)?));
                Some((name, ending))
            });
            endings.collect()
        };
        self.own_endings.get_or_init(read).get(&name).copied()
    }

    /// The `UMAPINFO` lump of each WAD that has one, with the WAD's name, in
    /// the order they were mounted.
    pub(crate) fn map_entry_lumps(&self) -> Vec<(&str, MapEntries)> {
        self.mount_ids()
            .filter_map(|mount| {
                let text = self.own_text(mount, "UMAPINFO")?;
                Some((self.mount_source(mount)?, MapEntries::read(&text)))
            })
            .collect()
    }
}

/// Gives `game` the entries of every lump; a later one replaces an earlier
/// one for the same map. Their episodes add up instead, but for those that
/// start on a map no WAD has.
pub(crate) fn apply(
    lumps: Vec<(&str, MapEntries)>,
    store: &ResourceStore,
    game: &mut GameDefinitions,
) {
    for (map, mut entry) in lumps.into_iter().flat_map(|(_, it)| it.entries) {
        // One that cannot be used leaves the ending that the others give.
        if let Some(own) = entry.finale.and_then(|it| store.own_ending(it)) {
            entry.ending = Some(Setting::Given(Ending::Own(own)));
        }
        game.episodes_mut().add(map, &entry);
        game.replace_map_entry(map, entry);
    }
    let added = &mut game.episodes_mut().added;
    added.retain(|(map, _)| store.find_map(*map).is_some());
}

/// Logs what was read, and what was left out.
pub(crate) fn log(lumps: &[(&str, MapEntries)], store: &ResourceStore) {
    for (source, MapEntries { entries, problems }) in lumps {
        info!(source, maps = entries.len(), "read a UMAPINFO lump");
        for Problem { line, kind } in problems {
            warn!(source, line, "UMAPINFO: {kind}");
        }
        for (map, entry) in entries {
            if !entry.episodes.is_empty() && store.find_map(*map).is_none() {
                warn!(source, %map, "UMAPINFO: an episode's map is missing");
            }
        }
    }
}

/// Something in a lump that was left out or that Redlink cannot do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Problem {
    /// The line it is on; the first is 1.
    line: usize,
    kind: ProblemKind,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.kind)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
enum ProblemKind {
    #[error("unknown text `{0}`")]
    UnknownText(String),
    #[error("`{0}` cannot be the name of a map")]
    NotAMap(String),
    #[error("the entry of {0} does not end with a brace")]
    Unclosed(LumpName),
    #[error("`{0}` has no value")]
    NoValue(String),
    #[error("`{0}` is not supported")]
    UnknownKey(String),
    #[error("`{key}` needs {expected}")]
    BadValue { key: String, expected: &'static str },
    #[error("the map needs {0}, which Redlink lacks")]
    Lacking(&'static str),
}
