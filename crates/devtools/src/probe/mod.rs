//! `redlink dev probe`: records how the engine plays, as text files of
//! digests, so two builds can be compared file by file. A change that must
//! not change play leaves every file the same.

mod digest;
mod numbers;
mod screens;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use crate::DevToolError;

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

/// One output file and how to make it.
#[derive(Clone, Debug)]
enum Subject {
    Numbers,
    Cheats,
}

impl Subject {
    fn file_name(&self) -> String {
        match self {
            Self::Numbers => "numbers.txt".to_owned(),
            Self::Cheats => "cheats.txt".to_owned(),
        }
    }

    fn record(&self) -> Result<String, DevToolError> {
        match self {
            Self::Numbers => Ok(numbers::numbers()),
            Self::Cheats => Ok(screens::cheats()),
        }
    }
}

/// Records every subject into `run.output`, on all processor threads, and
/// compares with `run.against` if given.
pub fn run_probe(
    run: &ProbeRun,
    mut report: impl Write,
) -> Result<(), DevToolError> {
    fs::create_dir_all(&run.output)?;
    let subjects = [Subject::Numbers, Subject::Cheats];
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    let threads = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(subject) =
                    subjects.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let written = subject.record().and_then(|text| {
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
