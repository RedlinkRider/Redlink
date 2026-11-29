use std::env;
use std::path::Path;
use std::process::{Command, ExitCode};

const REQUIRED_CHECKS: &[(&str, &[&str])] = &[
    ("formatting", &["fmt", "--all", "--check"]),
    ("tests", &["test", "--workspace"]),
    (
        "Clippy",
        &["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
    ),
    ("build", &["build", "--workspace"]),
];

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let subcommand = arguments.next();

    if subcommand.as_deref() != Some("check".as_ref())
        || arguments.next().is_some()
    {
        eprintln!("usage: cargo xtask check");
        return ExitCode::FAILURE;
    }

    run_required_checks()
}

fn run_required_checks() -> ExitCode {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");

    for (name, arguments) in REQUIRED_CHECKS {
        eprintln!("Checking {name}...");

        match Command::new("cargo")
            .args(*arguments)
            .current_dir(&workspace_root)
            .status()
        {
            Ok(status) if status.success() => {}
            Ok(status) => {
                eprintln!("{name} check failed with {status}");
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("could not run {name} check: {error}");
                return ExitCode::FAILURE;
            }
        }
    }

    eprintln!("All required checks passed.");
    ExitCode::SUCCESS
}
