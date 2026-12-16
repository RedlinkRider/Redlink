//! `redlink dev probe`: records how the engine plays, as text files of
//! digests, so two builds can be compared file by file. A change that must
//! not change play leaves every file the same.

mod damaged;
mod digest;
mod games;
mod lines;
mod numbers;
mod pickups;
mod raster;
mod screens;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use redlink_definitions::{GameMission, MapNamingScheme};
use redlink_engine::LevelOptions;
use redlink_resources::{LumpName, Palette, ResourceStore};

use crate::DevToolError;
use crate::level::{LoadedLevel, start_level};

/// What `redlink dev probe` records and where.
#[derive(Clone, Debug)]
pub struct ProbeRun {
    pub output: PathBuf,
    /// The folder of WADs to play. Doom-format PWADs run on `freedoom2.wad`,
    /// or `freedoom1.wad` for episode maps, from the same folder.
    pub wads: PathBuf,
    /// An earlier run's folder to compare with.
    pub against: Option<PathBuf>,
    /// Fewer maps and tics, for a first look.
    pub quick: bool,
    /// Only the WADs whose file name contains this.
    pub only: Option<String>,
}

/// The settings every subject reads.
pub(super) struct Probe {
    pub(super) wads: PathBuf,
    pub(super) quick: bool,
}

/// One output file and how to make it. A WAD's subjects name its file.
#[derive(Clone, Debug)]
enum Subject {
    Numbers,
    Cheats,
    Intermissions,
    Damaged,
    Raster(String),
    Pickups(String),
    Lines(String),
    Games(String),
}

impl Subject {
    fn file_name(&self) -> String {
        let per_wad = |subject: &str, wad: &str| {
            let stem = wad.get(..wad.len().saturating_sub(4)).unwrap_or(wad);
            format!("{subject}-{stem}.txt")
        };
        match self {
            Self::Numbers => "numbers.txt".to_owned(),
            Self::Cheats => "cheats.txt".to_owned(),
            Self::Intermissions => "intermissions.txt".to_owned(),
            Self::Damaged => "damaged.txt".to_owned(),
            Self::Raster(wad) => per_wad("raster", wad),
            Self::Pickups(wad) => per_wad("pickups", wad),
            Self::Lines(wad) => per_wad("lines", wad),
            Self::Games(wad) => per_wad("games", wad),
        }
    }

    fn record(&self, probe: &Probe) -> Result<String, DevToolError> {
        match self {
            Self::Numbers => Ok(numbers::numbers()),
            Self::Cheats => Ok(screens::cheats()),
            Self::Intermissions => screens::intermissions(probe),
            Self::Damaged => damaged::damaged(probe),
            Self::Raster(wad) => {
                Ok(raster::raster(probe, &Game::mount(probe, wad)?))
            }
            Self::Pickups(wad) => {
                Ok(pickups::pickups(probe, &Game::mount(probe, wad)?))
            }
            Self::Lines(wad) => {
                Ok(lines::lines(probe, &Game::mount(probe, wad)?))
            }
            Self::Games(wad) => {
                Ok(games::games(probe, &Game::mount(probe, wad)?, wad))
            }
        }
    }
}

/// Every subject: those of the whole engine, then each of `run.only`'s
/// WADs in the folder, in name order.
fn subjects(run: &ProbeRun) -> Result<Vec<Subject>, DevToolError> {
    let mut wads: Vec<String> = file_names(&run.wads)?
        .into_iter()
        .filter(|name| name.to_ascii_lowercase().ends_with(".wad"))
        .filter(|name| run.only.as_ref().is_none_or(|only| name.contains(only)))
        .collect();
    wads.sort();
    let mut subjects = vec![
        Subject::Numbers,
        Subject::Cheats,
        Subject::Intermissions,
        Subject::Damaged,
    ];
    for wad in wads {
        subjects.push(Subject::Games(wad.clone()));
        subjects.push(Subject::Raster(wad.clone()));
        subjects.push(Subject::Lines(wad.clone()));
        subjects.push(Subject::Pickups(wad));
    }
    Ok(subjects)
}

/// Records every subject into `run.output`, on all processor threads, and
/// compares with `run.against` if given.
pub fn run_probe(
    run: &ProbeRun,
    mut report: impl Write,
) -> Result<(), DevToolError> {
    fs::create_dir_all(&run.output)?;
    let probe = Probe { wads: run.wads.clone(), quick: run.quick };
    let subjects = subjects(run)?;
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    let threads = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(subject) =
                    subjects.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let written = subject.record(&probe).and_then(|text| {
                        let path = run.output.join(subject.file_name());
                        Ok(fs::write(path, text)?)
                    });
                    if let Err(error) = written
                        && let Ok(mut failures) = failures.lock()
                    {
                        failures
                            .push(format!("{}: {error}", subject.file_name()));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap_or_default();
    for failure in &failures {
        writeln!(report, "failed {failure}")?;
    }
    writeln!(
        report,
        "wrote {} files to {}",
        subjects.len() - failures.len(),
        run.output.display()
    )?;
    match &run.against {
        Some(base) => compare(base, &run.output, report),
        None => Ok(()),
    }
}

/// Reports each file of `base` that `output` lacks or holds differently.
fn compare(
    base: &Path,
    output: &Path,
    mut report: impl Write,
) -> Result<(), DevToolError> {
    let mut names = file_names(base)?;
    names.sort();
    let mut differences = 0;
    for name in &names {
        let same = fs::read(output.join(name)).ok()
            == Some(fs::read(base.join(name))?);
        if !same {
            writeln!(report, "DIFF {name}")?;
            differences += 1;
        }
    }
    let extra = file_names(output)?.len().saturating_sub(names.len());
    if extra > 0 {
        writeln!(report, "{extra} more files than {}", base.display())?;
        differences += extra;
    }
    if differences > 0 {
        return Err(DevToolError::ProbeDiffers(differences));
    }
    writeln!(report, "SAME ({} files)", names.len())?;
    Ok(())
}

fn file_names(folder: &Path) -> Result<Vec<String>, DevToolError> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(names)
}

/// One WAD mounted to play its own maps.
pub(super) struct Game {
    pub(super) store: ResourceStore,
    palette: Palette,
    /// The maps the WAD itself holds, in directory order.
    pub(super) maps: Vec<LumpName>,
    pub(super) scheme: MapNamingScheme,
    pub(super) mission: GameMission,
}

impl Game {
    /// Mounts `wad` from the probe's folder, on a Freedoom IWAD from there if
    /// it is a PWAD.
    pub(super) fn mount(
        probe: &Probe,
        wad: &str,
    ) -> Result<Self, DevToolError> {
        let path = probe.wads.join(wad);
        let mut store = ResourceStore::new();
        if !fs::read(&path)?.starts_with(b"IWAD") {
            let mut alone = ResourceStore::new();
            alone.mount_wad_path(&path)?;
            let episodes = alone
                .map_names()
                .iter()
                .any(|name| name.as_str().starts_with('E'));
            let base = if episodes { "freedoom1.wad" } else { "freedoom2.wad" };
            store.mount_wad_path(probe.wads.join(base))?;
        }
        let own = store.mount_wad_path(&path)?;
        let maps: Vec<LumpName> = store
            .map_names()
            .into_iter()
            .filter(|&name| {
                store.find_map(name).is_some_and(|id| id.mount() == own)
            })
            .collect();
        let (_, palette) = store.decode_game_palettes()?;
        let episodes =
            maps.first().is_some_and(|name| name.as_str().starts_with('E'));
        let (scheme, mission) = if episodes {
            (MapNamingScheme::Episodes, GameMission::Doom)
        } else {
            (MapNamingScheme::Numbered, GameMission::DoomII)
        };
        Ok(Self { store, palette, maps, scheme, mission })
    }

    /// Loads `map` as a new game. The error keeps its message and its
    /// details, since it is recorded.
    pub(super) fn load(
        &self,
        map: LumpName,
        options: LevelOptions,
    ) -> Result<LoadedLevel, String> {
        start_level(&self.store, map, &self.palette, options)
            .map_err(|error| format!("{error} | {error:?}"))
    }
}
