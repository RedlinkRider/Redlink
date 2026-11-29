#![forbid(unsafe_code)]

use std::env;
use std::path::Path;
use std::process::{Command, ExitCode};

use tracing::{error, info};
use tracing_subscriber::fmt::Subscriber;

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

    let mut arguments = env::args_os().skip(1);
    let subcommand = arguments.next();

    if subcommand.as_deref() != Some("check".as_ref())
        || arguments.next().is_some()
    {
        error!("usage: cargo xtask check");
        return ExitCode::FAILURE;
    }

    run_required_checks()
}

fn run_required_checks() -> ExitCode {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");

    for (name, arguments) in REQUIRED_CHECKS {
        info!(check = name, "running workspace check");

        match Command::new("cargo")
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

    info!("all required checks passed");
    ExitCode::SUCCESS
}
