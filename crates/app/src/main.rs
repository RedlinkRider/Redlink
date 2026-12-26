//! The Redlink application: command line, startup and the errors that end it.

#![forbid(unsafe_code)]

mod accessibility;
#[cfg(not(target_arch = "wasm32"))]
mod audio;
mod automap;
mod bindings;
#[cfg(not(target_arch = "wasm32"))]
mod cli;
#[cfg(not(target_arch = "wasm32"))]
mod config;
mod controls;
mod frame_value;
mod loading;
mod map_progression;
mod menu;
mod presentation_sounds;
#[cfg(not(target_arch = "wasm32"))]
mod saved_game;
mod screen;
mod session;
mod settings;
mod startup;
mod timing;
mod ui;
mod weapon_sprite;
#[cfg(target_arch = "wasm32")]
// Experimental and runtime-untested; WebAssembly is not a v1.0.0 target.
mod web;
mod window;
mod wipe;

use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::process::ExitCode;
#[cfg(not(target_arch = "wasm32"))]
use web_time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use clap::Parser;
#[cfg(not(target_arch = "wasm32"))]
use cli::{Cli, LaunchRequest, normalize_legacy_args};
use redlink_engine::{PlayerSpawnError, RuntimeMapError};
use redlink_render::RenderError;
use redlink_render::mesh::SceneError;
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
use redlink_resources::ResourceStore;
use redlink_resources::{LumpNameError, ResourceError};
#[cfg(not(target_arch = "wasm32"))]
use startup::load_startup_scene;
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
use startup::{inspect_actor_sim, inspect_map_geometry, inspect_world_sim};
use thiserror::Error;
#[cfg(not(target_arch = "wasm32"))]
use timing::FrameMeasurement;
#[cfg(not(target_arch = "wasm32"))]
use timing::StartupPhases;
#[cfg(not(target_arch = "wasm32"))]
use tracing::error;
#[cfg(not(target_arch = "wasm32"))]
use tracing_subscriber::fmt::Subscriber;
#[cfg(not(target_arch = "wasm32"))]
use window::run_window;

#[derive(Debug, Error)]
enum AppError {
    #[error(transparent)]
    Resource(#[from] ResourceError),
    #[error("specify a base IWAD with --iwad PATH")]
    #[cfg(not(target_arch = "wasm32"))]
    MissingIwad,
    #[error("IWAD did not produce a startup scene")]
    #[cfg(target_arch = "wasm32")]
    MissingStartupScene,
    #[error("the selected map {0} is not present in the mounted WADs")]
    MissingMap(String),
    #[error("--warp accepts one map value or an episode and map pair")]
    InvalidWarpArity,
    #[error("Redlink's built-in lump name is invalid: {0}")]
    InvalidBuiltInLumpName(#[from] LumpNameError),
    #[error("could not write IWAD report: {0}")]
    ReportOutput(#[from] io::Error),
    #[error("could not {operation}: {message}")]
    Platform { operation: &'static str, message: String },
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Scene(#[from] SceneError),
    #[error(transparent)]
    ScenePreparation(#[from] redlink_scene::ScenePreparationError),
    #[error(transparent)]
    RuntimeMap(#[from] RuntimeMapError),
    #[error("the saved game does not fit the map: {0}")]
    RestoreGame(#[from] redlink_engine::RestoreError),
    #[cfg(not(target_arch = "wasm32"))]
    #[error("could not read the saved game: {0}")]
    SavedGame(#[from] saved_game::SavedGameError),
    #[error("could not spawn player one: {0}")]
    PlayerSpawn(#[source] PlayerSpawnError),
    #[cfg(feature = "devtools")]
    #[error(transparent)]
    DevTool(#[from] redlink_devtools::DevToolError),
}

#[cfg(not(target_arch = "wasm32"))]
fn run(request: LaunchRequest) -> Result<(), AppError> {
    #[cfg(feature = "devtools")]
    if let Some(command) = request.dev_command.clone()
        && run_dev_command(&request, command)?
    {
        return Ok(());
    }
    let phases = StartupPhases::new(Instant::now());

    if request.iwad.is_none() {
        return Err(AppError::MissingIwad);
    }
    request.report_placeholders();
    let dev = request.dev_switches;
    let noclip = dev.dev_free_flight;
    let renderer = request
        .renderer
        .map(cli::RendererChoice::selection)
        .unwrap_or_default();
    let measure_frames = frame_measurement(&request);
    let double_escape_quits = dev.dev_double_escape_quits;
    let no_sound = request.no_sound;
    let no_sfx = request.no_sfx;
    let no_music = request.no_music;
    let loading_screen_min_seconds = dev.dev_loading_screen_min_seconds;
    // Measurements run with the defaults, and change no saved setting.
    let config = (!measure_frames.enabled())
        .then(|| config::ConfigFile::locate(request.config.clone()))
        .flatten();
    let saves = saved_game::SaveFolder::locate(
        request.save_dir.clone(),
        config.as_ref(),
    );
    let has_iwad = request.iwad.is_some();
    let new_game_request = has_iwad.then(|| request.clone());
    let startup_loader: Option<window::StartupLoader> = has_iwad.then(|| {
        Box::new(
            move |phases: &mut StartupPhases,
                  on_composition: &mut dyn FnMut(
                loading::LoadingComposition,
            ),
                  on_status: &mut dyn FnMut(&'static str)| {
                load_startup_scene(
                    &request,
                    phases,
                    |artwork| {
                        on_composition(artwork);
                    },
                    on_status,
                )
            },
        ) as window::StartupLoader
    });
    run_window(
        None,
        window::WindowOptions {
            config,
            saves,
            loader: startup_loader,
            new_game_request,
            loading_screen_min_seconds,
            flags: window::LaunchFlags {
                noclip,
                freeze: dev.dev_freeze,
                no_sound,
                no_sfx,
                no_music,
                renderer,
                measure_frames,
                double_escape_quits,
            },
        },
        phases,
    )
}

/// Runs a developer tool that works without a window. Returns false for
/// one that plays the game.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
fn run_dev_command(
    request: &LaunchRequest,
    command: redlink_devtools::DevCommand,
) -> Result<bool, AppError> {
    use redlink_devtools::DevCommand;
    match command {
        DevCommand::Gpu => {
            let backends = std::env::var("WGPU_BACKEND").ok();
            redlink_devtools::write_gpu_report(
                &redlink_render::probe_adapters(),
                backends.as_deref(),
                io::stdout().lock(),
            )?;
        }
        DevCommand::Iwad => {
            let path = request.iwad.as_deref().ok_or(AppError::MissingIwad)?;
            let mut resources = ResourceStore::new();
            let mount = resources.mount_wad_path(path)?;
            redlink_devtools::write_resource_report(
                &resources,
                mount,
                io::stdout().lock(),
            )?;
        }
        DevCommand::MapGeometry => inspect_map_geometry(request)?,
        DevCommand::Specials { numbers } => {
            startup::inspect_specials(request, &numbers)?;
        }
        DevCommand::ActorSim { tics, fire, god, at } => inspect_actor_sim(
            request,
            &redlink_devtools::ActorSimRun { tics, fire, god, at },
        )?,
        DevCommand::WorldSim {
            tics,
            forward,
            strafe,
            turn,
            use_line,
            fire,
            god,
            at,
        } => inspect_world_sim(
            request,
            &redlink_devtools::WorldSimRun {
                tics,
                forward,
                strafe,
                turn,
                use_line,
                fire,
                god,
                at,
            },
        )?,
        DevCommand::Snapshot {
            output,
            against,
            at,
            angle,
            pitch,
            size,
            fov,
            steps,
        } => {
            let view = redlink_devtools::SnapshotView {
                at,
                angle_degrees: angle.or(at.angle_degrees).unwrap_or(0.0),
                pitch_degrees: pitch,
                size,
                field_of_view_degrees: fov,
                renderer: request
                    .renderer
                    .map(cli::RendererChoice::selection)
                    .unwrap_or_default(),
                steps: steps.0,
            };
            startup::write_snapshot(
                request,
                &view,
                &output,
                against.as_deref(),
            )?;
        }
        DevCommand::ViewCoverage { views, min_pixels, size } => {
            startup::inspect_view_coverage(
                request,
                &redlink_devtools::ViewCoverageRun {
                    views,
                    min_pixels,
                    size,
                    renderer: request
                        .renderer
                        .map(cli::RendererChoice::selection)
                        .unwrap_or_default(),
                },
            )?;
        }
        DevCommand::Probe { output, wads, against, quick, only } => {
            redlink_devtools::run_probe(
                &redlink_devtools::ProbeRun {
                    output,
                    wads,
                    against,
                    quick,
                    only,
                },
                io::stdout().lock(),
            )?;
        }
        DevCommand::FrameStats { .. } => return Ok(false),
    }
    Ok(true)
}

#[cfg(not(target_arch = "wasm32"))]
fn frame_measurement(request: &LaunchRequest) -> FrameMeasurement {
    #[cfg(feature = "devtools")]
    if let Some(redlink_devtools::DevCommand::FrameStats { turn, fire, god }) =
        request.dev_command
    {
        return FrameMeasurement::On { turn, fire, god };
    }
    let _ = request;
    FrameMeasurement::Off
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> ExitCode {
    let arguments = normalize_legacy_args(std::env::args_os());
    let cli = match Cli::try_parse_from(arguments) {
        Ok(cli) => cli,
        Err(error) => {
            if error.print().is_err() {
                eprintln!("could not print command-line error");
            }
            return ExitCode::FAILURE;
        }
    };

    let level = match cli.verbose {
        0 => tracing::Level::WARN,
        1 => tracing::Level::INFO,
        2 => tracing::Level::DEBUG,
        _ => tracing::Level::TRACE,
    };
    if Subscriber::builder()
        .with_max_level(level)
        .with_writer(io::stderr)
        .without_time()
        .with_target(false)
        .try_init()
        .is_err()
    {
        eprintln!("could not initialize diagnostics");
        return ExitCode::FAILURE;
    }

    match run(LaunchRequest::from(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(run_error) => {
            error!(error = %run_error, "Redlink could not complete the request");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
