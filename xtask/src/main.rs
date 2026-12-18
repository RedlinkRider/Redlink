#![forbid(unsafe_code)]

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use tracing::{error, info};
use tracing_subscriber::fmt::Subscriber;

const REQUIRED_CHECKS: &[(&str, &[&str])] = &[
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
    ("tests", &["test", "--workspace"]),
    (
        "Clippy",
        &["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
    ),
    ("build", &["build", "--workspace"]),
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
    (
        "tests without developer tools",
        &["test", "--package", "redlink", "--no-default-features"],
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

    match parse_command(env::args_os().skip(1)) {
        Ok(XtaskCommand::Check) => run_required_checks(),
        Ok(XtaskCommand::Stats) => run_stats(),
        Err(message) => {
            error!(%message);
            ExitCode::FAILURE
        }
    }
}

enum XtaskCommand {
    Check,
    Stats,
}

fn parse_command(
    mut arguments: impl Iterator<Item = OsString>,
) -> Result<XtaskCommand, String> {
    let Some(subcommand) = arguments.next() else {
        return Err(usage().to_owned());
    };
    let Some(subcommand) = subcommand.to_str() else {
        return Err(usage().to_owned());
    };
    if arguments.next().is_some() {
        return Err(usage().to_owned());
    }

    match subcommand {
        "check" => Ok(XtaskCommand::Check),
        "stats" => Ok(XtaskCommand::Stats),
        _ => Err(usage().to_owned()),
    }
}

const fn usage() -> &'static str {
    "usage: cargo xtask check | cargo xtask stats"
}

fn run_required_checks() -> ExitCode {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");

    for (name, arguments) in REQUIRED_CHECKS {
        info!(check = name, "running workspace check");

        match Command::new("cargo")
            .arg("--locked")
            .args(*arguments)
            .current_dir(&workspace_root)
            .status()
        {
            Ok(status) if status.success() => {}
            Ok(status) => {
                error!(check = name, %status, "workspace check failed");
                return ExitCode::FAILURE;
            }
            Err(error) => {
                error!(check = name, %error, "could not run workspace check");
                return ExitCode::FAILURE;
            }
        }
    }

    for package in INDEPENDENT_CRATES {
        info!(package, "checking that the crate does not depend on the app");
        if let Err(message) = check_independent_crate(&workspace_root, package)
        {
            error!(package, %message, "crate independence check failed");
            return ExitCode::FAILURE;
        }
    }

    for (package, allowed) in RESTRICTED_CRATES {
        info!(package, "checking which crates depend on the crate");
        if let Err(message) =
            check_dependents(&workspace_root, package, allowed)
        {
            error!(package, %message, "dependent crate check failed");
            return ExitCode::FAILURE;
        }
    }

    info!("all required checks passed");
    ExitCode::SUCCESS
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

fn run_stats() -> ExitCode {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    match collect_workspace_stats(&workspace_root) {
        Ok(groups) => {
            print_stats(&groups);
            ExitCode::SUCCESS
        }
        Err(message) => {
            error!(%message, "could not count Rust lines");
            ExitCode::FAILURE
        }
    }
}

#[derive(Clone, Copy, Default)]
struct LineCounts {
    files: usize,
    lines: usize,
    code: usize,
    line_comments: usize,
    blank: usize,
}

impl LineCounts {
    fn add(&mut self, other: Self) {
        self.files += other.files;
        self.lines += other.lines;
        self.code += other.code;
        self.line_comments += other.line_comments;
        self.blank += other.blank;
    }
}

struct StatsGroup {
    name: String,
    counts: LineCounts,
}

fn collect_workspace_stats(
    workspace_root: &Path,
) -> Result<Vec<StatsGroup>, String> {
    let mut groups = Vec::new();
    let crates_root = workspace_root.join("crates");
    for entry in fs::read_dir(&crates_root).map_err(|error| {
        format!("could not read {}: {error}", crates_root.display())
    })? {
        let entry = entry
            .map_err(|error| format!("could not read crate entry: {error}"))?;
        let path = entry.path();
        if !entry
            .file_type()
            .map_err(|error| {
                format!("could not inspect {}: {error}", path.display())
            })?
            .is_dir()
            || !path.join("Cargo.toml").is_file()
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        groups.push(StatsGroup {
            name,
            counts: count_rust_files(&path.join("src"))?,
        });
    }
    groups.push(StatsGroup {
        name: "xtask".to_owned(),
        counts: count_rust_files(&workspace_root.join("xtask/src"))?,
    });
    groups.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(groups)
}

fn count_rust_files(root: &Path) -> Result<LineCounts, String> {
    let mut totals = LineCounts::default();
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(&directory).map_err(|error| {
            format!("could not read {}: {error}", directory.display())
        })? {
            let entry = entry.map_err(|error| {
                format!("could not read directory entry: {error}")
            })?;
            let path = entry.path();
            let file_type = entry.file_type().map_err(|error| {
                format!("could not inspect {}: {error}", path.display())
            })?;
            if file_type.is_dir() {
                directories.push(path);
            } else if file_type.is_file()
                && path.extension().is_some_and(|extension| extension == "rs")
            {
                let source = fs::read_to_string(&path).map_err(|error| {
                    format!("could not read {}: {error}", path.display())
                })?;
                totals.add(count_lines(&source));
            }
        }
    }
    Ok(totals)
}

fn count_lines(source: &str) -> LineCounts {
    let mut counts = LineCounts { files: 1, ..LineCounts::default() };
    for line in source.lines() {
        counts.lines += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            counts.blank += 1;
        } else if trimmed.starts_with("//") {
            counts.line_comments += 1;
        } else {
            counts.code += 1;
        }
    }
    counts
}

fn print_stats(groups: &[StatsGroup]) {
    println!("Rust lines of code");
    println!("group       files  lines   code  //only  blank");
    let mut totals = LineCounts::default();
    for group in groups {
        let counts = group.counts;
        println!(
            "{:<10} {:>5} {:>6} {:>6} {:>7} {:>6}",
            group.name,
            counts.files,
            counts.lines,
            counts.code,
            counts.line_comments,
            counts.blank
        );
        totals.add(counts);
    }
    println!(
        "{:<10} {:>5} {:>6} {:>6} {:>7} {:>6}",
        "total",
        totals.files,
        totals.lines,
        totals.code,
        totals.line_comments,
        totals.blank
    );
    println!(
        "`//only` counts lines whose first non-whitespace characters are `//`; inline and block comments remain code lines."
    );
}

#[cfg(test)]
mod tests {
    use super::{
        XtaskCommand, app_only_dependencies, count_lines, parse_command,
        unexpected_dependents,
    };
    use std::ffi::OsString;

    #[test]
    fn line_counter_keeps_inline_comments_with_code() {
        let counts = count_lines("\n// note\nlet value = 1; // note\n");

        assert_eq!(counts.files, 1);
        assert_eq!(counts.lines, 3);
        assert_eq!(counts.blank, 1);
        assert_eq!(counts.line_comments, 1);
        assert_eq!(counts.code, 1);
    }

    #[test]
    fn stats_accepts_no_arguments_after_the_subcommand() {
        let command = parse_command([OsString::from("stats")].into_iter());

        assert!(matches!(command, Ok(XtaskCommand::Stats)));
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
