//! Which WADs a game launches with: those the player names, and those that
//! their `GAMECONF` lumps ask for.

use std::path::{Path, PathBuf};

use crustywad::Wad;
use tracing::{info, warn};

use crate::checksum::checksum;
use crate::store::file_name;
use crate::{Executable, GameConf, ResourceError, WadKind, iwad};

/// The files with ID24's own pictures and sounds, the first one found counts:
/// the one that comes with Doom + Doom II, then Freedoom's free one.
const SHARED_FILES: [&str; 2] = ["id24res.wad", "fd24res.wad"];

/// A WAD that is read but not mounted yet.
pub(crate) struct WadFile {
    pub(crate) path: PathBuf,
    pub(crate) wad: Wad,
    pub(crate) md5: String,
}

impl WadFile {
    pub(crate) fn open(path: &Path) -> Result<Self, ResourceError> {
        let source_label = || path.display().to_string();
        let bytes = std::fs::read(path).map_err(|error| {
            ResourceError::Read { source_label: source_label(), error }
        })?;
        let md5 = checksum(&bytes);
        let wad =
            Wad::from_bytes(bytes).map_err(|error| ResourceError::Parse {
                source_label: source_label(),
                error: Box::new(error),
            })?;
        Ok(Self { path: path.to_owned(), wad, md5 })
    }

    pub(crate) fn source_label(&self) -> String {
        self.path.display().to_string()
    }

    fn is_named(&self, name: &str) -> bool {
        file_name(&self.source_label()).eq_ignore_ascii_case(name)
    }

    fn folder(&self) -> PathBuf {
        match self.path.parent() {
            Some(folder) if folder != Path::new("") => folder.to_owned(),
            _ => PathBuf::from("."),
        }
    }

    fn game_conf(&self) -> Option<GameConf> {
        let index =
            self.wad.lumps().iter().rposition(|it| it.name() == "GAMECONF")?;
        let lump = self.wad.lump_bytes(index)?;
        Some(GameConf::read(&self.source_label(), lump))
    }

    /// Whether Redlink knows this as a main game.
    fn is_known_iwad(&self) -> bool {
        let label = self.source_label();
        let maps = self.wad.map_groups();
        let found = iwad::identify(
            Some(&self.md5),
            file_name(&label),
            &self.wad,
            &maps,
        );
        WadKind::from(self.wad.kind()) == WadKind::Iwad
            && matches!(found, Ok(Some(_)))
    }
}

/// The WADs to mount, in this order.
pub(crate) struct LoadList {
    /// ID24's own pictures and sounds. The main game may replace them.
    pub(crate) shared: Option<WadFile>,
    pub(crate) iwad: WadFile,
    pub(crate) files: Vec<WadFile>,
    /// What all WADs that the player named say together.
    pub(crate) conf: GameConf,
}

impl LoadList {
    /// Reads the `GAMECONF` lumps of the player's WADs. The WADs they name
    /// load too, each before the one that asks for it, but the lumps of those
    /// are not followed.
    pub(crate) fn new(iwad: WadFile, given: Vec<WadFile>) -> Self {
        let home = iwad.folder();
        let mut folders = vec![home.clone()];
        let player_files: Vec<_> =
            given.iter().map(|it| real_path(&it.path)).collect();
        let mut list = Self {
            shared: None,
            iwad,
            files: Vec::new(),
            conf: GameConf::default(),
        };
        if let Some(conf) = list.iwad.game_conf() {
            list.follow(conf, std::slice::from_ref(&home), &player_files);
        }
        for file in given {
            if let Some(conf) = file.game_conf() {
                let places = [file.folder(), home.clone()];
                list.follow(conf, &places, &player_files);
                folders.push(file.folder());
            }
            list.files.push(file);
        }
        if list.conf.executable == Some(Executable::Id24) {
            warn!(
                "a WAD asks for ID24, whose skies, things, weapons, line \
                 specials, status bars and screens do not work yet"
            );
            list.add_shared_file(&folders);
        }
        list
    }

    /// Adds what one lump asks for. Its files are looked for in `places`.
    fn follow(
        &mut self,
        conf: GameConf,
        places: &[PathBuf],
        player_files: &[PathBuf],
    ) {
        if let Some(name) = &conf.iwad
            && !self.iwad.is_named(name)
        {
            match open_first(name, places) {
                Some(found) if found.is_known_iwad() => {
                    info!(
                        iwad = found.source_label(),
                        instead_of = self.iwad.source_label(),
                        "using the main game that GAMECONF names"
                    );
                    self.iwad = found;
                }
                Some(found) => warn!(
                    file = found.source_label(),
                    "GAMECONF names a file that is no known main game"
                ),
                None => warn!(
                    name,
                    playing = self.iwad.source_label(),
                    "the main game that GAMECONF names was not found"
                ),
            }
        }
        for name in &conf.pwads {
            let Some(found) = open_first(name, places) else {
                warn!(name, "a WAD that GAMECONF names was not found");
                continue;
            };
            let path = real_path(&found.path);
            // A WAD the player names stays where the player put it.
            if !player_files.contains(&path)
                && self.files.iter().all(|it| real_path(&it.path) != path)
            {
                self.files.push(found);
            }
        }
        self.conf.add(conf);
    }

    fn add_shared_file(&mut self, folders: &[PathBuf]) {
        let is_shared =
            |file: &WadFile| SHARED_FILES.iter().any(|it| file.is_named(it));
        if self.files.iter().any(is_shared) {
            return;
        }
        self.shared =
            SHARED_FILES.iter().find_map(|name| open_first(name, folders));
        if self.shared.is_none() {
            warn!(
                "ID24's own pictures and sounds are missing: no {} was found",
                SHARED_FILES.join(" or ")
            );
        }
    }
}

/// Reads the file called `name`, in upper or lower case, from the first
/// folder that has it.
fn open_first(name: &str, folders: &[PathBuf]) -> Option<WadFile> {
    let path = folders.iter().find_map(|folder| find(name, folder))?;
    WadFile::open(&path)
        .inspect_err(|error| warn!("skipping a file GAMECONF needs: {error}"))
        .ok()
}

fn find(name: &str, folder: &Path) -> Option<PathBuf> {
    let exact = folder.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let own = path.file_name().unwrap_or_default();
            own.eq_ignore_ascii_case(name) && path.is_file()
        })
        .min()
}

/// The path to compare files by, whatever way it was written.
fn real_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}
