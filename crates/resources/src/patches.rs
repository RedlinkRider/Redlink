//! The DeHackEd patches a game launches with, and its definitions with them.

use std::path::Path;
use std::sync::OnceLock;

use redlink_definitions::GameDefinitions;
use tracing::{info, warn};

use crate::checksum::{WadIdentity, checksum};
use crate::dehacked::{Patch, Problem, ProblemKind};
use crate::store::file_name;
use crate::{ResourceError, ResourceStore};

/// A patch from a file of its own, not from a WAD.
pub(crate) struct PatchFile {
    source_label: String,
    bytes: Vec<u8>,
    md5: String,
}

impl ResourceStore {
    /// Reads a DeHackEd patch from a file, as the original's `-deh` does. It
    /// applies after the `DEHACKED` lumps of the WADs and after the files
    /// before it. See the [example](Self::game_definitions).
    ///
    /// # Errors
    ///
    /// Reports a file that cannot be read with its path. Mistakes in the
    /// patch are no error: [`Self::game_definitions`] logs them.
    pub fn mount_patch_path(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<(), ResourceError> {
        let path = path.as_ref();
        let source_label = path.display().to_string();
        match std::fs::read(path) {
            Ok(bytes) => self.mount_patch_bytes(source_label, bytes),
            Err(error) => {
                return Err(ResourceError::Read { source_label, error });
            }
        }
        Ok(())
    }

    /// As [`Self::mount_patch_path`], for a patch that is already read.
    pub fn mount_patch_bytes(
        &mut self,
        source_label: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) {
        let bytes = bytes.into();
        self.patches.push(PatchFile {
            source_label: source_label.into(),
            md5: checksum(&bytes),
            bytes,
        });
        self.game_definitions = OnceLock::new();
    }

    /// The file name and checksum of every patch from a file of its own, in
    /// the order they apply. See the [example](Self::game_definitions).
    pub fn mounted_patches(
        &self,
    ) -> impl ExactSizeIterator<Item = WadIdentity<'_>> {
        self.patches.iter().map(|patch| WadIdentity {
            file_name: file_name(&patch.source_label),
            md5: &patch.md5,
        })
    }

    /// The actors, weapons and states of the game with every mounted patch:
    /// first the `DEHACKED` lumps of all WADs in the order they were mounted,
    /// then the [patch files](Self::mount_patch_path).
    ///
    /// The first call after a mount applies the patches and logs what they
    /// ask for in vain. The patched definitions then stay in memory until the
    /// program ends, as levels refer to them.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_resources::ResourceStore;
    ///
    /// let mut store = ResourceStore::new();
    /// assert_eq!(store.game_definitions(), GameDefinitions::builtin());
    ///
    /// store.mount_patch_bytes("mods/tough.deh", "Thing 2\nHit points = 99\n");
    /// let zombie = store.game_definitions().map_thing(3004);
    /// assert_eq!(zombie.map(|it| it.health), Some(99));
    /// let names: Vec<_> =
    ///     store.mounted_patches().map(|it| it.file_name).collect();
    /// assert_eq!(names, ["tough.deh"]);
    /// ```
    #[must_use]
    pub fn game_definitions(&self) -> &'static GameDefinitions {
        self.game_definitions.get_or_init(|| {
            let mut patched = None;
            let lumps = self.patch_lumps();
            let files = self
                .patches
                .iter()
                .map(|patch| (patch.source_label.as_str(), &*patch.bytes));
            for (source, bytes) in lumps.into_iter().chain(files) {
                let game = patched
                    .get_or_insert_with(|| GameDefinitions::builtin().clone());
                apply(source, bytes, game);
            }
            match patched {
                Some(game) => Box::leak(Box::new(game)),
                None => GameDefinitions::builtin(),
            }
        })
    }

    /// Every `DEHACKED` lump with the WAD it is in. A later one adds to the
    /// ones before it instead of replacing them.
    fn patch_lumps(&self) -> Vec<(&str, &[u8])> {
        self.mount_ids()
            .filter_map(|mount| {
                Some((self.mount_source(mount)?, self.mount_entries(mount)?))
            })
            .flat_map(|(source, entries)| entries.map(move |id| (source, id)))
            .filter(|&(_, id)| {
                self.info(id)
                    .is_some_and(|info| info.name.as_str() == "DEHACKED")
            })
            .filter_map(|(source, id)| Some((source, self.bytes(id).ok()?)))
            .collect()
    }
}

/// Applies one patch and logs each kind of problem once.
fn apply(source: &str, bytes: &[u8], game: &mut GameDefinitions) {
    let patch = Patch::read(bytes);
    let not_applied = patch.apply(game);
    info!(source, blocks = patch.blocks.len(), "applied a DeHackEd patch");
    let mut kinds: Vec<(&Problem, usize)> = Vec::new();
    for problem in patch.problems.iter().chain(&not_applied) {
        let same = |it: &&mut (&Problem, usize)| it.0.kind == problem.kind;
        match kinds.iter_mut().find(same) {
            Some((_, count)) => *count += 1,
            None => kinds.push((problem, 1)),
        }
    }
    for (Problem { line, kind }, count) in kinds {
        report(source, *line, kind, count);
    }
}

fn report(source: &str, line: usize, kind: &ProblemKind, count: usize) {
    warn!(source, line, count, "DeHackEd: {kind}");
}
