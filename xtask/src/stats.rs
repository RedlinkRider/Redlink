//! `cargo xtask stats`: Rust source lines by crate.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use tracing::error;

pub(crate) fn run() -> ExitCode {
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
    use super::count_lines;

    #[test]
    fn line_counter_keeps_inline_comments_with_code() {
        let counts = count_lines("\n// note\nlet value = 1; // note\n");

        assert_eq!(counts.files, 1);
        assert_eq!(counts.lines, 3);
        assert_eq!(counts.blank, 1);
        assert_eq!(counts.line_comments, 1);
        assert_eq!(counts.code, 1);
    }
}
