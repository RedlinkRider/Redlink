//! `redlink-probe`: records how the engine plays, as text files of digests, so
//! two builds can be compared file by file. A change that must not change play
//! leaves every file the same.

#![forbid(unsafe_code)]

mod damaged;
mod digest;
mod games;
mod lines;
mod numbers;
mod pickups;
mod raster;
mod screens;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use clap::Parser;
use redlink_definitions::{GameMission, MapNamingScheme};
use redlink_devtools::{DevToolError, LoadedLevel, start_level};
use redlink_engine::LevelOptions;
use redlink_resources::{LumpName, Palette, ResourceStore};

/// Play scripted games and use every special line on each WAD in a folder, and
/// record digests of how the engine played to OUT. Two builds that play the
/// same write the same files.
#[derive(Clone, Debug, Parser)]
#[command(name = "redlink-probe", version)]
struct ProbeRun {
    /// The folder to write the files to.
    #[arg(value_name = "OUT")]
    output: PathBuf,
    /// The folder of WADs to play. PWADs run on `freedoom2.wad`, or
    /// `freedoom1.wad` for episode maps, from the same folder.
    #[arg(long, value_name = "DIR", default_value = ".")]
    wads: PathBuf,
    /// An earlier run's folder; report each file that differs from it.
    #[arg(long, value_name = "BASE")]
    against: Option<PathBuf>,
    /// Fewer maps and tics, for a first look.
    #[arg(long)]
    quick: bool,
    /// Only the WADs whose file name contains NAME.
    #[arg(long, value_name = "NAME")]
    only: Option<String>,
}

fn main() -> ExitCode {
    match run_probe(&ProbeRun::parse(), io::stdout().lock()) {
        Ok(Verdict::Fine) => ExitCode::SUCCESS,
        Ok(Verdict::NoWads) => {
            eprintln!("no WAD to play");
            ExitCode::FAILURE
        }
        Ok(Verdict::Unplayed(wads)) => {
            eprintln!("{wads} WADs could not be played");
            ExitCode::FAILURE
        }
        Ok(Verdict::Different(differences)) => {
            eprintln!("{differences} files differ from the earlier run");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// How a run ended. One that left out a WAD proves nothing about it, so it
/// never counts as the same.
#[derive(Debug, Eq, PartialEq)]
enum Verdict {
    /// Every WAD was played, and no file differs from an earlier run's.
    Fine,
    NoWads,
    /// How many WADs have no recorded games.
    Unplayed(usize),
    /// How many files differ from the earlier run.
    Different(usize),
}

/// The settings every subject reads.
struct Probe {
    wads: PathBuf,
    quick: bool,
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

    const fn is_games(&self) -> bool {
        matches!(self, Self::Games(_))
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
fn run_probe(
    run: &ProbeRun,
    mut report: impl Write,
) -> Result<Verdict, DevToolError> {
    let probe = Probe { wads: run.wads.clone(), quick: run.quick };
    let subjects = subjects(run)?;
    if !subjects.iter().any(Subject::is_games) {
        return Ok(Verdict::NoWads);
    }
    fs::create_dir_all(&run.output)?;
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
                        failures.push((subject, error));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap_or_default();
    for (subject, error) in &failures {
        writeln!(report, "failed {}: {error}", subject.file_name())?;
    }
    writeln!(
        report,
        "wrote {} files to {}",
        subjects.len() - failures.len(),
        run.output.display()
    )?;
    let unplayed =
        failures.iter().filter(|(subject, _)| subject.is_games()).count();
    if unplayed > 0 {
        return Ok(Verdict::Unplayed(unplayed));
    }
    let differences = match &run.against {
        Some(base) => compare(base, &run.output, report)?,
        None => 0,
    };
    Ok(match differences {
        0 => Verdict::Fine,
        _ => Verdict::Different(differences),
    })
}

/// Reports each file of `base` that `output` lacks or holds differently, and
/// returns their number.
fn compare(
    base: &Path,
    output: &Path,
    mut report: impl Write,
) -> Result<usize, DevToolError> {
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
    if differences == 0 {
        writeln!(report, "SAME ({} files)", names.len())?;
    }
    Ok(differences)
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
struct Game {
    store: ResourceStore,
    palette: Palette,
    /// The maps the WAD itself holds, in directory order.
    maps: Vec<LumpName>,
    scheme: MapNamingScheme,
    mission: GameMission,
}

impl Game {
    /// Mounts `wad` from the probe's folder, on a Freedoom IWAD from there if
    /// it is a PWAD.
    fn mount(probe: &Probe, wad: &str) -> Result<Self, DevToolError> {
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
    fn load(
        &self,
        map: LumpName,
        options: LevelOptions,
    ) -> Result<LoadedLevel, String> {
        start_level(&self.store, map, &self.palette, options)
            .map_err(|error| format!("{error} | {error:?}"))
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, io, process};

    use super::{ProbeRun, Verdict, run_probe};

    #[test]
    fn a_run_that_left_out_a_wad_is_never_fine() {
        let folder =
            env::temp_dir().join(format!("redlink-probe-{}", process::id()));
        let wads = folder.join("wads");
        fs::create_dir_all(&wads).unwrap();
        fs::write(wads.join("broken.wad"), "not a WAD").unwrap();
        let verdict = |only: &str| {
            let run = ProbeRun {
                output: folder.join("out"),
                wads: wads.clone(),
                against: None,
                quick: true,
                only: Some(only.to_owned()),
            };
            run_probe(&run, io::sink()).unwrap()
        };

        let missing = verdict("missing");
        let broken = verdict("broken");
        fs::remove_dir_all(&folder).unwrap();

        assert_eq!(missing, Verdict::NoWads);
        assert_eq!(broken, Verdict::Unplayed(1));
    }
}
