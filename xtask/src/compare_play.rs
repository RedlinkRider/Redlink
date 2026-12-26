//! Checks that what is staged plays like an earlier commit, by running the
//! `redlink-probe` of each and comparing what they record.

use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use tracing::{error, info};

use super::snapshot::{Snapshot, export, lock, tree_id};
use super::target_folder;

/// Compares `base` with the index. `options` go to both probes.
pub(crate) fn run(root: &Path, base: &str, options: &[String]) -> ExitCode {
    match compare(root, base, options) {
        Ok(()) => {
            info!(base, "what is staged plays the same");
            ExitCode::SUCCESS
        }
        Err(message) => {
            error!(%message, "comparison failed");
            ExitCode::FAILURE
        }
    }
}

fn compare(root: &Path, base: &str, options: &[String]) -> Result<(), String> {
    let folder = target_folder(root)?.join("compare-play");
    let _lock = lock(&folder)?;
    let base = Snapshot::Revision(base.to_owned());
    let base_probe = build(root, &folder, &base)?;
    let staged_probe = build(root, &folder, &Snapshot::Staged)?;

    // One after the other, as each uses every processor thread.
    let base_record = empty_folder(folder.join("base"))?;
    let staged_record = empty_folder(folder.join("staged"))?;
    info!("playing the base commit");
    probe(Command::new(base_probe).arg(&base_record).args(options))?;
    info!("playing what is staged");
    probe(
        Command::new(staged_probe)
            .arg(&staged_record)
            .args(options)
            .arg("--against")
            .arg(&base_record),
    )
}

/// Returns the snapshot's probe, kept by tree so that the base commit of a
/// series is built once.
fn build(
    root: &Path,
    folder: &Path,
    snapshot: &Snapshot,
) -> Result<PathBuf, String> {
    let tree = tree_id(root, snapshot)?;
    let kept = folder.join(format!("redlink-probe-{tree}{EXE_SUFFIX}"));
    if kept.exists() {
        info!(%tree, "the probe is already built");
        return Ok(kept);
    }

    info!(%tree, "building the probe");
    // Both snapshots take turns in one folder. Each turn writes the files that
    // differ anew, so Cargo sees them as changed.
    let source = folder.join("source");
    export(root, &tree, &folder.join("index"), &source)?;
    let target = folder.join("target");
    let status = Command::new("cargo")
        .args(["build", "--release", "--locked"])
        .args(["--package", "redlink-devtools", "--bin", "redlink-probe"])
        .current_dir(&source)
        .env("CARGO_TARGET_DIR", &target)
        // As in a snapshot check, the snapshot names its own toolchain.
        .env_remove("RUSTUP_TOOLCHAIN")
        .status()
        .map_err(|error| format!("could not run cargo: {error}"))?;
    if !status.success() {
        return Err(format!("could not build tree {tree}: {status}"));
    }

    let built =
        target.join("release").join(format!("redlink-probe{EXE_SUFFIX}"));
    // Renamed into place, so an interrupted copy is never taken for a probe.
    let partial = folder.join("partial");
    fs::copy(&built, &partial)
        .and_then(|_| fs::rename(&partial, &kept))
        .map_err(|error| format!("could not keep the probe: {error}"))?;
    Ok(kept)
}

/// Runs a probe in the caller's folder, which its options are relative to.
fn probe(command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("could not run the probe: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("the probe ended with {status}"))
    }
}

/// Removes an earlier comparison's record.
fn empty_folder(folder: PathBuf) -> Result<PathBuf, String> {
    match fs::remove_dir_all(&folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(format!("could not empty {}: {error}", folder.display()))
        }
        _ => Ok(folder),
    }
}
