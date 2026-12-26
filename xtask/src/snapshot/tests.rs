use std::path::{Path, PathBuf};
use std::{env, fs, process};

use super::{Snapshot, export, git, lock, tree_id};

/// An empty repository in a temporary folder, removed when dropped.
pub(crate) struct Repository(PathBuf);

impl Repository {
    /// None inside a Git hook, whose variables would lead every command here
    /// to the repository being committed to.
    pub(crate) fn new(name: &str) -> Option<Self> {
        if ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"]
            .iter()
            .any(|variable| env::var_os(variable).is_some())
        {
            return None;
        }
        let folder =
            env::temp_dir().join(format!("xtask-{name}-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        git(&folder, None, &["init", "--quiet"]).unwrap();
        Some(Self(folder))
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.0
    }

    pub(crate) fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }

    pub(crate) fn stage_all(&self) {
        git(&self.0, None, &["add", "--all", "--", "*.txt"]).unwrap();
    }

    /// Exports what is staged to the same copy each time.
    fn export_staged(&self) -> PathBuf {
        let tree = tree_id(&self.0, &Snapshot::Staged).unwrap();
        let source = self.0.join("copy");
        export(&self.0, &tree, &self.0.join("copy-index"), &source).unwrap();
        source
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(folder: &Path, file: &str) -> String {
    fs::read_to_string(folder.join(file)).unwrap()
}

#[test]
fn a_snapshot_holds_what_is_staged_and_not_what_is_on_disk() {
    let Some(repository) = Repository::new("staged") else { return };
    repository.write("a.txt", "staged");
    repository.stage_all();
    repository.write("a.txt", "edited later");
    repository.write("forgotten.txt", "never added");

    let copy = repository.export_staged();

    assert_eq!(read(&copy, "a.txt"), "staged");
    assert!(!copy.join("forgotten.txt").exists());
    assert_eq!(read(&repository.0, "a.txt"), "edited later");
}

#[test]
fn the_next_snapshot_reuses_the_copy_and_changes_only_what_differs() {
    let Some(repository) = Repository::new("again") else { return };
    repository.write("same.txt", "same");
    repository.write("removed.txt", "old");
    repository.write("changed.txt", "old");
    repository.stage_all();
    let copy = repository.export_staged();
    let written =
        |file: &str| fs::metadata(copy.join(file)).unwrap().modified().unwrap();
    let before = written("same.txt");
    // An edit in the copy itself must not survive either.
    fs::write(copy.join("changed.txt"), "edited in the copy").unwrap();

    fs::remove_file(repository.0.join("removed.txt")).unwrap();
    repository.write("changed.txt", "new");
    repository.stage_all();
    repository.export_staged();

    assert_eq!(written("same.txt"), before);
    assert_eq!(read(&copy, "changed.txt"), "new");
    assert!(!copy.join("removed.txt").exists());
}

#[test]
fn a_revision_that_does_not_exist_is_an_error() {
    let Some(repository) = Repository::new("missing") else { return };

    let snapshot = Snapshot::Revision("no-such-commit".to_owned());

    assert!(tree_id(&repository.0, &snapshot).is_err());
}

#[test]
fn a_second_run_is_refused_until_the_first_ends() {
    let folder = env::temp_dir().join(format!("xtask-lock-{}", process::id()));

    let first = lock(&folder).unwrap();
    let during = lock(&folder);
    first.unlock().unwrap();
    let after = lock(&folder);
    fs::remove_dir_all(&folder).unwrap();

    assert!(during.is_err());
    assert!(after.is_ok());
}
