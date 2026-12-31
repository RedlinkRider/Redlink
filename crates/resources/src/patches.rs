//! The DeHackEd patches a game launches with, and its definitions with them
//! and with the map entries of its WADs.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use redlink_definitions::{
    CompatLevel, CompatibilityStandard, GameDefinitions,
};
use tracing::{info, warn};

use crate::checksum::{WadIdentity, checksum};
use crate::dehacked::{BlockKind, Patch, Problem, ProblemKind};
use crate::store::file_name;
use crate::{MountId, ResourceError, ResourceId, ResourceStore, umapinfo};

/// A patch from a file of its own, not from a WAD.
pub(crate) struct PatchFile {
    source_label: String,
    /// Of the file and those it includes.
    md5: String,
    /// The patch, cut where it includes others, and those in between; each
    /// with its file.
    parts: Vec<(String, Patch)>,
}

impl ResourceStore {
    /// Reads a DeHackEd patch from a file, as the original's `-deh` does. It
    /// applies after the `DEHACKED` lumps of the WADs and after the files
    /// before it. See the [example](Self::game_definitions).
    ///
    /// Files that the patch includes are read too, first from its own folder,
    /// then from the current one.
    ///
    /// # Errors
    ///
    /// Reports a file that cannot be read with its path. Mistakes in the
    /// patch, such as an included file that is missing, are no error:
    /// [`Self::game_definitions`] logs them.
    pub fn mount_patch_path(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<(), ResourceError> {
        let path = path.as_ref();
        let source_label = path.display().to_string();
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return Err(ResourceError::Read { source_label, error });
            }
        };
        let mut reader = IncludeReader::default();
        reader.read(path, bytes);
        self.mount_patch(PatchFile {
            source_label,
            md5: checksum(&reader.bytes),
            parts: reader.parts,
        });
        Ok(())
    }

    /// As [`Self::mount_patch_path`], for a patch that is already read. It
    /// cannot include files.
    pub fn mount_patch_bytes(
        &mut self,
        source_label: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) {
        let (source_label, bytes) = (source_label.into(), bytes.into());
        self.mount_patch(PatchFile {
            md5: checksum(&bytes),
            parts: vec![(source_label.clone(), Patch::read(&bytes))],
            source_label,
        });
    }

    fn mount_patch(&mut self, patch: PatchFile) {
        self.patches.push(patch);
        self.forget_definitions();
    }

    /// Makes the definitions anew when next asked for.
    pub(crate) fn forget_definitions(&mut self) {
        self.game_definitions = OnceLock::new();
        self.older_definitions = Default::default();
        self.sky_definitions = OnceLock::new();
        self.own_endings = OnceLock::new();
        self.interlevels = OnceLock::new();
        self.demo_loop = OnceLock::new();
        self.status_bars = OnceLock::new();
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
    /// then the [patch files](Self::mount_patch_path). Also what the
    /// `UMAPINFO` lumps say about maps; for each map the entry of the WAD
    /// mounted last counts. The flats that a `SKYDEFS` lump makes a sky are
    /// among them, too.
    ///
    /// What ID24 adds is there only if a `GAMECONF` lump asks for ID24, or if
    /// one of the patches [shows](Patch::standard) that it needs it.
    ///
    /// The first call after a mount applies all this and logs what it asks
    /// for in vain. The patched definitions then stay in memory until the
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
            let maps = self.map_entry_lumps();
            let patched =
                !self.patch_lumps().is_empty() || !self.patches.is_empty();
            let builtin = if self.has_id24() {
                GameDefinitions::with_id24()
            } else {
                GameDefinitions::builtin()
            };
            let skies = &self.sky_definitions().flats;
            if !patched && maps.is_empty() && skies.is_empty() {
                return builtin;
            }
            let mut game = builtin.clone();
            self.apply_patches(&mut game, apply);
            umapinfo::log(&maps, self);
            umapinfo::apply(maps, self, &mut game);
            skies.keys().for_each(|&flat| game.add_sky_flat(flat));
            Box::leak(Box::new(game))
        })
    }

    /// The [definitions](Self::game_definitions) for the map at marker `map`.
    ///
    /// If its WAD names its level in a `COMPLVL` lump, they hold nothing
    /// newer: patches cannot use it, and what they ask for in vain is logged.
    /// The `UMAPINFO` entries count in full.
    /// Any other WAD gets all of the [game's](Self::game_definitions), as many
    /// use MBF's additions without saying so.
    #[must_use]
    pub fn definitions_for(&self, map: ResourceId) -> &'static GameDefinitions {
        let mount = map.mount();
        let newest = self.game_definitions().newest_standard();
        let older = Some(mount)
            .filter(|&mount| !self.is_base_iwad(mount))
            .and_then(|mount| self.declared_level(mount))
            .map(CompatLevel::standard)
            .filter(|it| !it.includes(newest));
        let Some((standard, made)) = older.and_then(|standard| {
            Some((standard, self.older_definitions.get(standard as usize)?))
        }) else {
            return self.game_definitions();
        };
        made.get_or_init(|| {
            let mut game = GameDefinitions::builtin_for(standard);
            self.apply_patches(&mut game, apply_older);
            umapinfo::apply(self.map_entry_lumps(), self, &mut game);
            let skies = &self.sky_definitions().flats;
            skies.keys().for_each(|&flat| game.add_sky_flat(flat));
            Box::leak(Box::new(game))
        })
    }

    /// Whether the game has what ID24 adds.
    fn has_id24(&self) -> bool {
        let id24 = CompatibilityStandard::Id24;
        if let Some(executable) = self.game_conf.executable {
            return executable.level().standard() == id24;
        }
        let needs_id24 = |patch: &Patch| patch.standard() == Some(id24);
        let undeclared =
            self.mount_ids().filter(|&it| self.declared_level(it).is_none());
        self.patch_lumps_of(undeclared)
            .iter()
            .any(|(_, bytes)| needs_id24(&Patch::read(bytes)))
            || self
                .patches
                .iter()
                .flat_map(|it| &it.parts)
                .any(|(_, patch)| needs_id24(patch))
    }

    fn apply_patches(
        &self,
        game: &mut GameDefinitions,
        apply: fn(&str, &Patch, &mut GameDefinitions),
    ) {
        for (source, bytes) in self.patch_lumps() {
            apply(source, &Patch::read(bytes), game);
        }
        for (source, patch) in self.patches.iter().flat_map(|it| &it.parts) {
            apply(source, patch, game);
        }
    }

    /// Every `DEHACKED` lump with the WAD it is in. A later one adds to the
    /// ones before it instead of replacing them.
    fn patch_lumps(&self) -> Vec<(&str, &[u8])> {
        self.patch_lumps_of(self.mount_ids())
    }

    fn patch_lumps_of(
        &self,
        mounts: impl Iterator<Item = MountId>,
    ) -> Vec<(&str, &[u8])> {
        mounts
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

/// Reads a patch file and those it includes, in the order they apply.
#[derive(Default)]
struct IncludeReader {
    /// The files being read: the first includes the second, and so on.
    open: Vec<PathBuf>,
    /// Everything that was read.
    bytes: Vec<u8>,
    parts: Vec<(String, Patch)>,
}

impl IncludeReader {
    fn read(&mut self, path: &Path, bytes: Vec<u8>) {
        let source = path.display().to_string();
        let mut patch = Patch::read(&bytes);
        self.bytes.extend(bytes);
        self.open.push(path.to_owned());
        for block in std::mem::take(&mut patch.blocks) {
            let BlockKind::Include { file, without_texts } = &block.kind else {
                patch.blocks.push(block);
                continue;
            };
            let before = std::mem::take(&mut patch);
            self.parts.push((source.clone(), before));
            let included = self.parts.len();
            if let Err(reason) = self.include(path, file) {
                let kind = ProblemKind::Include { file: file.clone(), reason };
                patch.problems.push(Problem { line: block.line, kind });
            }
            if *without_texts {
                for (_, patch) in self.parts.iter_mut().skip(included) {
                    let is_text =
                        |kind: &_| matches!(kind, BlockKind::Text { .. });
                    patch.blocks.retain(|block| !is_text(&block.kind));
                }
            }
        }
        self.parts.push((source, patch));
        self.open.pop();
    }

    fn include(&mut self, from: &Path, file: &str) -> Result<(), String> {
        let beside = from.with_file_name(file);
        let path = if beside.exists() { beside } else { file.into() };
        // The original of this, Boom, would read such a file for ever.
        let same = |open: &PathBuf| {
            open == &path
                || open.canonicalize().ok() == path.canonicalize().ok()
        };
        if self.open.iter().any(same) {
            return Err("it includes itself".to_owned());
        }
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        self.read(&path, bytes);
        Ok(())
    }
}

/// Applies one patch and logs each kind of problem once.
fn apply(source: &str, patch: &Patch, game: &mut GameDefinitions) {
    let not_applied = patch.apply(game);
    info!(source, blocks = patch.blocks.len(), "applied a DeHackEd patch");
    log(source, patch.problems.iter().chain(&not_applied));
}

/// Applies one patch to the definitions of an older standard, and logs only
/// what is too new for it. The rest is logged with the full definitions.
fn apply_older(source: &str, patch: &Patch, game: &mut GameDefinitions) {
    let not_applied = patch.apply(game);
    let too_new = |it: &&Problem| matches!(it.kind, ProblemKind::TooNew(_));
    log(source, not_applied.iter().filter(too_new));
}

fn log<'a>(source: &str, problems: impl Iterator<Item = &'a Problem>) {
    let mut kinds: Vec<(&Problem, usize)> = Vec::new();
    for problem in problems {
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
