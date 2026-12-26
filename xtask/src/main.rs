//! Runs the workspace's checks, measures commits, compares how two versions
//! play and counts the workspace's source lines.

#![forbid(unsafe_code)]

mod commit_size;
mod compare_play;
mod docs;
mod snapshot;
mod stats;

use std::env;
use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use snapshot::Snapshot;
use tracing::{error, info};
use tracing_subscriber::fmt::Subscriber;

type Check = (&'static str, &'static [&'static str]);

/// The half of the checks that runs what it builds.
const TEST_CHECKS: &[Check] = &[
    ("tests", &["test", "--workspace"]),
    ("build", &["build", "--workspace"]),
    (
        "tests without developer tools",
        &["test", "--package", "redlink", "--no-default-features"],
    ),
];

/// The half that only reads the code. The dependency checks end it.
const LINT_CHECKS: &[Check] = &[
    ("dependency policy", &["deny", "--offline", "--locked", "check"]),
    ("formatting", &["fmt", "--all", "--check"]),
    (
        "public library documentation",
        &[
            "doc",
            "--no-deps",
            "-p",
            "redlink-definitions",
            "-p",
            "redlink-resources",
            "-p",
            "redlink-engine",
            "-p",
            "redlink-render",
            "-p",
            "redlink-scene",
        ],
    ),
    (
        "Clippy",
        &["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
    ),
    (
        "Clippy without developer tools",
        &[
            "clippy",
            "--package",
            "redlink",
            "--all-targets",
            "--no-default-features",
            "--",
            "-D",
            "warnings",
        ],
    ),
];

/// Crates that use the libraries only, and what they must never depend on.
const INDEPENDENT_CRATES: &[&str] = &["redlink-devtools", "redlink-samples"];
const APP_ONLY_CRATES: &[&str] =
    &["redlink", "winit", "redlink-input", "redlink-ui"];
/// Crates that only the listed crates may depend on.
const RESTRICTED_CRATES: &[(&str, &[&str])] =
    &[("redlink-devtools", &["redlink"]), ("redlink-samples", &[])];

fn main() -> ExitCode {
    if Subscriber::builder()
        .with_max_level(tracing::Level::INFO)
        .without_time()
        .with_target(false)
        .try_init()
        .is_err()
    {
        eprintln!("could not initialize diagnostics");
        return ExitCode::FAILURE;
    }

    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    match parse_command(env::args_os().skip(1)) {
        Ok(XtaskCommand::Check(None)) => run_required_checks(&workspace_root),
        Ok(XtaskCommand::Check(Some(snapshot))) => {
            snapshot::check(&workspace_root, &snapshot)
        }
        Ok(XtaskCommand::CommitSize(request)) => {
            commit_size::run(&workspace_root, &request)
        }
        Ok(XtaskCommand::ComparePlay { base, options }) => {
            compare_play::run(&workspace_root, &base, &options)
        }
        Ok(XtaskCommand::Stats) => stats::run(),
        Err(message) => {
            error!(%message);
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
enum XtaskCommand {
    /// Check the working tree, or a snapshot instead.
    Check(Option<Snapshot>),
    /// Measure a commit against the size limits.
    CommitSize(commit_size::Request),
    /// Compare how the `base` commit and the index play. `options` are the
    /// probe's.
    ComparePlay {
        base: String,
        options: Vec<String>,
    },
    Stats,
}

fn parse_command(
    arguments: impl Iterator<Item = OsString>,
) -> Result<XtaskCommand, String> {
    let arguments = arguments
        .map(OsString::into_string)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| usage().to_owned())?;
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();

    match arguments[..] {
        ["check"] => Ok(XtaskCommand::Check(None)),
        ["check", "--staged"] => {
            Ok(XtaskCommand::Check(Some(Snapshot::Staged)))
        }
        ["check", "--commit", revision] => Ok(XtaskCommand::Check(Some(
            Snapshot::Revision(revision.to_owned()),
        ))),
        ["commit-size", ref options @ ..] => {
            commit_size::Request::parse(options)
                .map(XtaskCommand::CommitSize)
                .ok_or_else(|| usage().to_owned())
        }
        ["compare-play", base, ref options @ ..] if !base.starts_with('-') => {
            Ok(XtaskCommand::ComparePlay {
                base: base.to_owned(),
                options: options.iter().map(ToString::to_string).collect(),
            })
        }
        ["stats"] => Ok(XtaskCommand::Stats),
        _ => Err(usage().to_owned()),
    }
}

const fn usage() -> &'static str {
    "usage: cargo xtask check [--staged | --commit REV] | \
     cargo xtask commit-size [--staged [--subject TEXT] | --commit REV] \
     [--reason TEXT] [--mechanical] | \
     cargo xtask compare-play BASE [PROBE OPTIONS] | cargo xtask stats"
}

fn run_required_checks(workspace_root: &Path) -> ExitCode {
    info!(check = "documents", "running workspace check");
    match docs::check(workspace_root) {
        Ok(problems) if problems.is_empty() => {}
        Ok(problems) => {
            for problem in problems {
                error!("{problem}");
            }
            return ExitCode::FAILURE;
        }
        Err(message) => {
            error!(%message, "could not check the documents");
            return ExitCode::FAILURE;
        }
    }

    let lint_folder = match target_folder(workspace_root) {
        Ok(folder) => folder.join("lint"),
        Err(message) => {
            error!(%message);
            return ExitCode::FAILURE;
        }
    };
    let failures = Failures::default();
    thread::scope(|scope| {
        scope.spawn(|| {
            for (name, arguments) in LINT_CHECKS {
                failures.unless_any(name, || {
                    run_apart(workspace_root, &lint_folder, arguments)
                });
            }
            failures.unless_any("crate dependencies", || {
                check_dependencies(workspace_root)
            });
        });
        for (name, arguments) in TEST_CHECKS {
            failures.unless_any(name, || run_shown(workspace_root, arguments));
        }
    });

    let failed = failures.names();
    if failed.is_empty() {
        info!("all required checks passed");
        ExitCode::SUCCESS
    } else {
        error!("failed: {}", failed.join(", "));
        ExitCode::FAILURE
    }
}

/// The checks that failed, shared by both halves so that neither starts
/// another check after a failure.
#[derive(Default)]
struct Failures(Mutex<Vec<&'static str>>);

impl Failures {
    fn unless_any(
        &self,
        name: &'static str,
        check: impl FnOnce() -> Result<(), String>,
    ) {
        if !self.names().is_empty() {
            return;
        }
        info!(check = name, "running workspace check");
        if let Err(message) = check() {
            error!(check = name, %message, "workspace check failed");
            self.lock().push(name);
        }
    }

    fn names(&self) -> Vec<&'static str> {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<&'static str>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Runs Cargo with its output shown as it comes.
fn run_shown(root: &Path, arguments: &[&str]) -> Result<(), String> {
    let status = Command::new("cargo")
        .arg("--locked")
        .args(arguments)
        .current_dir(root)
        .status()
        .map_err(|error| format!("could not run cargo: {error}"))?;
    if status.success() { Ok(()) } else { Err(status.to_string()) }
}

/// Runs Cargo beside [`run_shown`]: in a build folder of its own, since two
/// runs in one folder wait for each other, and with its output shown whole
/// when it ends.
fn run_apart(
    root: &Path,
    target: &Path,
    arguments: &[&str],
) -> Result<(), String> {
    let mut command = Command::new("cargo");
    command
        .arg("--locked")
        .args(arguments)
        .current_dir(root)
        .env("CARGO_TARGET_DIR", target)
        .stdin(Stdio::null());
    if io::stderr().is_terminal()
        && env::var_os("CARGO_TERM_COLOR").is_none()
        && env::var_os("NO_COLOR").is_none()
    {
        command.env("CARGO_TERM_COLOR", "always");
    }
    let mut output = command
        .output()
        .map_err(|error| format!("could not run cargo: {error}"))?;
    output.stdout.append(&mut output.stderr);
    io::stderr()
        .lock()
        .write_all(&output.stdout)
        .map_err(|error| format!("could not show the output: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(output.status.to_string())
    }
}

/// Cargo's build folder, which Git ignores and `cargo clean` empties.
fn target_folder(root: &Path) -> Result<PathBuf, String> {
    let folder = env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), PathBuf::from);
    std::path::absolute(folder)
        .map_err(|error| format!("could not find the target folder: {error}"))
}

fn check_dependencies(root: &Path) -> Result<(), String> {
    for package in INDEPENDENT_CRATES {
        check_independent_crate(root, package)
            .map_err(|message| format!("{package}: {message}"))?;
    }
    for (package, allowed) in RESTRICTED_CRATES {
        check_dependents(root, package, allowed)
            .map_err(|message| format!("{package}: {message}"))?;
    }
    Ok(())
}

fn check_independent_crate(
    workspace_root: &Path,
    package: &str,
) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(["--locked", "tree", "--quiet", "--package", package])
        .args(["--edges", "normal,build,dev", "--prefix", "none"])
        .args(["--format", "{p}"])
        .current_dir(workspace_root)
        .output()
        .map_err(|error| format!("could not run cargo tree: {error}"))?;
    if !output.status.success() {
        return Err(format!("cargo tree failed: {}", output.status));
    }
    let tree = String::from_utf8_lossy(&output.stdout);
    let found = app_only_dependencies(&tree);
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!("depends on {}", found.join(", ")))
    }
}

fn check_dependents(
    workspace_root: &Path,
    package: &str,
    allowed: &[&str],
) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(["--locked", "tree", "--quiet", "--workspace"])
        .args(["--invert", package])
        .args(["--edges", "normal,build,dev", "--prefix", "none"])
        .args(["--format", "{p}"])
        .current_dir(workspace_root)
        .output()
        .map_err(|error| format!("could not run cargo tree: {error}"))?;
    if !output.status.success() {
        return Err(format!("cargo tree failed: {}", output.status));
    }
    let tree = String::from_utf8_lossy(&output.stdout);
    let found = unexpected_dependents(&tree, package, allowed);
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!("{} depend on it", found.join(", ")))
    }
}

/// The crates in inverted `cargo tree` output, one package per line, that
/// are neither `package` nor `allowed`.
fn unexpected_dependents<'a>(
    tree: &'a str,
    package: &str,
    allowed: &[&str],
) -> Vec<&'a str> {
    let mut found: Vec<&str> = tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| *name != package && !allowed.contains(name))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// The app-only crates named in `cargo tree` output, one package per line.
fn app_only_dependencies(tree: &str) -> Vec<&str> {
    let mut found: Vec<&str> = tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| APP_ONLY_CRATES.contains(name))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::{
        Failures, Snapshot, XtaskCommand, app_only_dependencies, parse_command,
        unexpected_dependents,
    };
    use std::ffi::OsString;

    fn parse(arguments: &[&str]) -> Result<XtaskCommand, String> {
        parse_command(arguments.iter().map(OsString::from))
    }

    #[test]
    fn stats_accepts_no_arguments_after_the_subcommand() {
        assert_eq!(parse(&["stats"]), Ok(XtaskCommand::Stats));
        assert!(parse(&["stats", "--staged"]).is_err());
    }

    #[test]
    fn check_takes_the_working_tree_the_index_or_one_commit() {
        let commit = Snapshot::Revision("main".to_owned());

        assert_eq!(parse(&["check"]), Ok(XtaskCommand::Check(None)));
        assert_eq!(
            parse(&["check", "--staged"]),
            Ok(XtaskCommand::Check(Some(Snapshot::Staged)))
        );
        assert_eq!(
            parse(&["check", "--commit", "main"]),
            Ok(XtaskCommand::Check(Some(commit)))
        );
        assert!(parse(&["check", "--commit"]).is_err());
        assert!(parse(&["check", "--stagd"]).is_err());
    }

    #[test]
    fn compare_play_takes_a_commit_and_leaves_the_rest_to_the_probe() {
        assert_eq!(
            parse(&["compare-play", "main", "--only", "freedoom"]),
            Ok(XtaskCommand::ComparePlay {
                base: "main".to_owned(),
                options: vec!["--only".to_owned(), "freedoom".to_owned()],
            })
        );
        assert!(parse(&["compare-play"]).is_err());
        assert!(parse(&["compare-play", "--quick"]).is_err());
    }

    #[test]
    fn no_check_starts_after_one_failed() {
        let failures = Failures::default();

        failures.unless_any("first", || Ok(()));
        failures.unless_any("second", || Err("broken".to_owned()));
        failures.unless_any("third", || panic!("must not run"));

        assert_eq!(failures.names(), ["second"]);
    }

    #[test]
    fn the_tree_check_names_each_app_only_crate_once() {
        let tree = "redlink-devtools v0.7.0 (/x)\nwinit v0.30.0\n\
                    redlink-render v0.7.0 (/x)\nwinit v0.30.0 (*)\n\
                    redlink-ui v0.7.0 (/x)\nredlink-uix v1.0.0\n";

        assert_eq!(app_only_dependencies(tree), ["redlink-ui", "winit"]);
    }

    #[test]
    fn the_dependents_check_names_each_crate_not_allowed_once() {
        let tree = "redlink-devtools v0.8.0 (/x)\nredlink v0.8.0 (/x)\n\
                    redlink-render v0.8.0 (/x)\nredlink-render v0.8.0 (*)\n";

        assert_eq!(
            unexpected_dependents(tree, "redlink-devtools", &["redlink"]),
            ["redlink-render"]
        );
        assert!(
            unexpected_dependents(
                tree,
                "redlink-devtools",
                &["redlink", "redlink-render"]
            )
            .is_empty()
        );
    }
}
