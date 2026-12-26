//! `cargo xtask commit-size`: the size and subject of a commit, against the
//! limits in the engineering standards.

use std::path::Path;
use std::process::ExitCode;

use tracing::{error, info, warn};

use super::snapshot::{Snapshot, git};
use super::stats::is_test_file;

const PRODUCTION_WITHOUT_REASON: usize = 300;
const PRODUCTION: usize = 800;
const TESTS: usize = 800;
const TOTAL: usize = 1_200;
/// Besides documentation.
const FILES: usize = 15;
/// A commit below this explains in its body why it stands alone.
const SMALL: usize = 20;
const SUBJECT_LENGTH: usize = 72;

/// Which commit to measure, and what its author says about it.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Request {
    snapshot: Snapshot,
    /// The planned subject of what is staged.
    subject: Option<String>,
    /// Why the commit can't be split.
    reason: Option<String>,
    /// Only moves, renames, formatting, generated code or imported data,
    /// which the size limits don't cover.
    mechanical: bool,
}

impl Request {
    /// Reads the options in any order. None if they make no sense.
    pub(crate) fn parse(arguments: &[&str]) -> Option<Self> {
        let (mut snapshot, mut subject, mut reason) = (None, None, None);
        let mut mechanical = false;
        let mut rest = arguments.iter();
        while let Some(option) = rest.next() {
            let mut text = || {
                let value = rest.next().map(|value| value.trim());
                value.filter(|value| !value.is_empty()).map(str::to_owned)
            };
            let repeated = match *option {
                "--staged" => snapshot.replace(Snapshot::Staged).is_some(),
                "--commit" => {
                    snapshot.replace(Snapshot::Revision(text()?)).is_some()
                }
                "--subject" => subject.replace(text()?).is_some(),
                "--reason" => reason.replace(text()?).is_some(),
                "--mechanical" => std::mem::replace(&mut mechanical, true),
                _ => return None,
            };
            if repeated {
                return None;
            }
        }
        let snapshot = snapshot.unwrap_or(Snapshot::Staged);
        // An existing commit has a subject of its own.
        if subject.is_some() && snapshot != Snapshot::Staged {
            return None;
        }
        Some(Self { snapshot, subject, reason, mechanical })
    }
}

/// Reports the commit's size, and fails if it or the subject breaks a rule.
pub(crate) fn run(root: &Path, request: &Request) -> ExitCode {
    let (size, subject) = match measure(root, request) {
        Ok(measured) => measured,
        Err(message) => {
            error!(%message, "could not measure the commit");
            return ExitCode::FAILURE;
        }
    };
    info!(
        "lines: {} production, {} test, {} documentation, {} in total; \
         files besides documentation: {}",
        size.production,
        size.tests,
        size.documentation,
        size.total(),
        size.files
    );
    match &subject {
        Some(subject) => info!("subject: {subject}"),
        None => info!("subject: not checked, name it with --subject"),
    }

    let version_step = subject.as_deref().is_some_and(is_version);
    if !request.mechanical && !version_step && size.total() < SMALL {
        warn!(
            "under {SMALL} lines: the body must say why the change stands alone"
        );
    }
    let mut problems = Vec::new();
    if !request.mechanical {
        problems.extend(size.problems(request.reason.is_some()));
    }
    problems.extend(subject.as_deref().and_then(subject_problem));
    for problem in &problems {
        error!("{problem}");
    }
    if problems.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The size of the requested commit, and its subject if that is known.
fn measure(
    root: &Path,
    request: &Request,
) -> Result<(Size, Option<String>), String> {
    // Without rename detection set here, the user's Git settings would decide.
    const NUMSTAT: [&str; 4] = ["--numstat", "-z", "-M", "--no-ext-diff"];
    let (numstat, subject) = match &request.snapshot {
        Snapshot::Staged => {
            let arguments = [&["diff", "--cached"], &NUMSTAT[..]].concat();
            (git(root, None, &arguments)?, request.subject.clone())
        }
        Snapshot::Revision(revision) => {
            let commit = format!("{revision}^{{commit}}");
            let verify = ["rev-parse", "--verify", "--end-of-options", &commit];
            let commit = git(root, None, &verify)?;
            let show = ["show", "--diff-merges=first-parent", "--format="];
            let arguments = [&show, &NUMSTAT[..], &[&commit]].concat();
            let log = ["log", "-1", "--format=%s", &commit];
            (git(root, None, &arguments)?, Some(git(root, None, &log)?))
        }
    };
    Ok((Size::from_numstat(&numstat)?, subject))
}

/// Lines added and deleted, by what they are for.
#[derive(Debug, Default, Eq, PartialEq)]
struct Size {
    production: usize,
    tests: usize,
    documentation: usize,
    /// Files besides documentation.
    files: usize,
}

impl Size {
    /// Adds up what `git diff --numstat -z` prints: a record per file with
    /// the lines added and deleted and the path. For a renamed file the path
    /// is empty, and the old and new paths follow as records of their own.
    fn from_numstat(numstat: &str) -> Result<Self, String> {
        let mut size = Self::default();
        let mut records = numstat.split_terminator('\0');
        while let Some(record) = records.next() {
            let unreadable = || format!("unexpected line from git: {record}");
            let mut fields = record.splitn(3, '\t');
            let mut field = || fields.next().ok_or_else(unreadable);
            let (added, deleted, mut path) = (field()?, field()?, field()?);
            if path.is_empty() {
                path = records.nth(1).ok_or_else(unreadable)?;
            }
            let count = |lines: &str| match lines {
                // A binary file has no lines.
                "-" => Ok(0),
                _ => lines.parse::<usize>().map_err(|_| unreadable()),
            };
            size.add(Path::new(path), count(added)? + count(deleted)?);
        }
        Ok(size)
    }

    fn add(&mut self, path: &Path, lines: usize) {
        if path.extension().is_some_and(|extension| extension == "md") {
            self.documentation += lines;
            return;
        }
        self.files += 1;
        let fixture =
            path.components().any(|part| part.as_os_str() == "testdata");
        if fixture || is_test_file(path) {
            self.tests += lines;
        } else {
            self.production += lines;
        }
    }

    const fn total(&self) -> usize {
        self.production + self.tests + self.documentation
    }

    /// The limits this size breaks.
    fn problems(&self, has_reason: bool) -> Vec<String> {
        let mut problems: Vec<_> = [
            ("production lines", self.production, PRODUCTION),
            ("test lines", self.tests, TESTS),
            ("lines in total", self.total(), TOTAL),
            ("files besides documentation", self.files, FILES),
        ]
        .into_iter()
        .filter(|(_, count, limit)| count > limit)
        .map(|(what, count, limit)| {
            format!("{count} {what}, but at most {limit} are allowed")
        })
        .collect();
        if !has_reason
            && (PRODUCTION_WITHOUT_REASON + 1..=PRODUCTION)
                .contains(&self.production)
        {
            problems.push(format!(
                "{} production lines: over {PRODUCTION_WITHOUT_REASON}, say \
                 with --reason why the commit can't be split",
                self.production
            ));
        }
        problems
    }
}

/// What is wrong with a subject, as far as its form can tell.
fn subject_problem(subject: &str) -> Option<String> {
    let length = subject.chars().count();
    if length > SUBJECT_LENGTH {
        return Some(format!(
            "the subject has {length} characters, but at most \
             {SUBJECT_LENGTH} are allowed"
        ));
    }
    let prefixed = subject.split_once(": ").is_some_and(|(prefix, change)| {
        !prefix.is_empty()
            && !prefix.contains(char::is_whitespace)
            && !change.trim().is_empty()
    });
    (!prefixed && !is_version(subject)).then(|| {
        "the subject needs a subsystem prefix, as in `resources/audio: \
         Decode MUS music scores`, or must be only a version"
            .to_owned()
    })
}

/// Whether `subject` is that of a version step, such as `v0.1.0`.
fn is_version(subject: &str) -> bool {
    subject.strip_prefix('v').is_some_and(|version| {
        let is_number = |part: &str| {
            !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
        };
        version.split('.').count() == 3 && version.split('.').all(is_number)
    })
}

#[cfg(test)]
mod tests;
