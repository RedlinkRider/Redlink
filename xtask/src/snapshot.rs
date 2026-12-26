//! Checks exactly what a commit holds or will hold, in a copy of its own, so
//! changes that are not part of it cannot hide a failure.

use std::fs::{self, File, TryLockError};
use std::path::Path;
use std::process::{Command, ExitCode};

use tracing::{error, info};

use super::target_folder;

/// What to check.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Snapshot {
    /// The Git index: what the next commit will hold.
    Staged,
    /// An existing commit, or anything else that names a tree.
    Revision(String),
}

/// Runs the snapshot's own `cargo xtask check` on it.
pub(crate) fn check(root: &Path, snapshot: &Snapshot) -> ExitCode {
    match run(root, snapshot) {
        Ok(tree) => {
            info!(%tree, "the snapshot passed");
            ExitCode::SUCCESS
        }
        Err(message) => {
            error!(%message, "snapshot check failed");
            ExitCode::FAILURE
        }
    }
}

/// Returns the ID of the tree that passed.
fn run(root: &Path, snapshot: &Snapshot) -> Result<String, String> {
    let folder = target_folder(root)?.join("snapshot-check");
    let _lock = lock(&folder)?;
    let tree = tree_id(root, snapshot)?;
    let source = folder.join("source");
    export(root, &tree, &folder.join("index"), &source)?;

    info!(%tree, folder = %source.display(), "checking the snapshot");
    let status = Command::new("cargo")
        .args(["xtask", "check"])
        .current_dir(&source)
        .env("CARGO_TARGET_DIR", folder.join("target"))
        // Rustup sets this to the working tree's toolchain, but the snapshot
        // names its own.
        .env_remove("RUSTUP_TOOLCHAIN")
        .status()
        .map_err(|error| format!("could not run cargo: {error}"))?;
    if status.success() {
        Ok(tree)
    } else {
        Err(format!("tree {tree}: {status}"))
    }
}

/// Keeps `folder` to this run until the returned file is dropped. A second run
/// would swap the files the first one is building.
pub(crate) fn lock(folder: &Path) -> Result<File, String> {
    let failed =
        |error| format!("could not lock {}: {error}", folder.display());
    fs::create_dir_all(folder).map_err(failed)?;
    let file = File::create(folder.join("lock")).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => {
            Err(format!("another run is using {}", folder.display()))
        }
        Err(TryLockError::Error(error)) => Err(failed(error)),
    }
}

pub(crate) fn tree_id(
    root: &Path,
    snapshot: &Snapshot,
) -> Result<String, String> {
    match snapshot {
        Snapshot::Staged => git(root, None, &["write-tree"]),
        Snapshot::Revision(revision) => {
            let tree = format!("{revision}^{{tree}}");
            git(
                root,
                None,
                &["rev-parse", "--verify", "--end-of-options", &tree],
            )
        }
    }
}

/// Makes `source` hold the files of `tree`. The copy and its `index` stay for
/// the next run, so only files that differ are written and Cargo rebuilds
/// only what they affect.
pub(crate) fn export(
    root: &Path,
    tree: &str,
    index: &Path,
    source: &Path,
) -> Result<(), String> {
    fs::create_dir_all(source).map_err(|error| {
        format!("could not create {}: {error}", source.display())
    })?;
    git(
        root,
        Some(Copy { index, source }),
        &["read-tree", "--reset", "-u", tree],
    )?;
    Ok(())
}

/// The files and the index Git works on instead of the repository's own.
pub(crate) struct Copy<'a> {
    index: &'a Path,
    source: &'a Path,
}

/// Runs Git in `root` and returns what it printed.
pub(crate) fn git(
    root: &Path,
    copy: Option<Copy<'_>>,
    arguments: &[&str],
) -> Result<String, String> {
    let mut command = Command::new("git");
    command.args(arguments).current_dir(root);
    if let Some(Copy { index, source }) = copy {
        command.env("GIT_INDEX_FILE", index).env("GIT_WORK_TREE", source);
    }
    let output = command
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        let message = String::from_utf8_lossy(&output.stderr);
        Err(format!("git failed: {}", message.trim()))
    }
}

#[cfg(test)]
pub(crate) mod tests;
