#![forbid(unsafe_code)]

mod automap;
#[cfg(not(target_arch = "wasm32"))]
mod cli;
mod controls;
mod frame_value;
mod hud;
mod loading;
mod map_progression;
mod menu;
mod screen;
mod session;
mod settings;
mod startup;
mod things;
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
#[cfg(not(target_arch = "wasm32"))]
use redlink_devtools::frame_stats::FrameMeasurement;
use redlink_engine::{LevelLoadError, PlayerSpawnError, RuntimeMapError};
use redlink_render::RenderError;
use redlink_render::mesh::SceneError;
#[cfg(not(target_arch = "wasm32"))]
use redlink_render::{GpuCullingMode, probe_adapters};
#[cfg(not(target_arch = "wasm32"))]
use redlink_resources::ResourceStore;
use redlink_resources::{LumpNameError, ResourceError};
#[cfg(not(target_arch = "wasm32"))]
use startup::{inspect_actor_sim, inspect_map_geometry, load_startup_scene};
use thiserror::Error;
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
    RuntimeMap(#[from] RuntimeMapError),
    #[error(transparent)]
    LevelLoad(#[from] LevelLoadError),
    #[error("player-one start is not usable: {0:?}")]
    PlayerSpawn(PlayerSpawnError),
    #[error(transparent)]
    DevTool(#[from] redlink_devtools::DevToolError),
}

#[cfg(not(target_arch = "wasm32"))]
fn run(request: LaunchRequest) -> Result<(), AppError> {
    if request.inspect_gpu {
        let backends = std::env::var("WGPU_BACKEND").ok();
        redlink_devtools::write_gpu_report(
            &probe_adapters(),
            backends.as_deref(),
            io::stdout().lock(),
        )?;
        return Ok(());
    }
    if request.inspect_iwad {
        return inspect_iwad(&request);
    }
    if request.inspect_map_geometry {
        return inspect_map_geometry(&request);
    }
    if let Some(tics) = request.inspect_actor_sim {
        return inspect_actor_sim(&request, tics);
    }
    let phases = StartupPhases::new(Instant::now());

    if request.iwad.is_none() {
        return Err(AppError::MissingIwad);
    }
    request.report_placeholders();
    let noclip = request.noclip;
    let renderer = request
        .renderer
        .map(cli::RendererChoice::selection)
        .unwrap_or_default();
    let measure_frames = match (request.frame_stats, request.frame_stats_turn) {
        (false, _) => FrameMeasurement::Off,
        (true, false) => FrameMeasurement::Still,
        (true, true) => FrameMeasurement::Turning,
    };
    let double_escape_quits = request.dev_double_escape_quits;
    let gpu_culling = match (request.dev_gpu_culling, request.dev_gpu_occlusion)
    {
        (_, true) => GpuCullingMode::Occlusion,
        (true, false) => GpuCullingMode::Frustum,
        (false, false) => GpuCullingMode::Off,
    };
    let loading_screen_min_seconds = request.dev_loading_screen_min_seconds;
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
            loader: startup_loader,
            new_game_request,
            loading_screen_min_seconds,
            flags: window::LaunchFlags {
                noclip,
                renderer,
                measure_frames,
                double_escape_quits,
                gpu_culling,
            },
        },
        phases,
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn inspect_iwad(request: &LaunchRequest) -> Result<(), AppError> {
    let path = request.iwad.as_deref().ok_or(AppError::MissingIwad)?;
    let mut resources = ResourceStore::new();
    let mount = resources.mount_wad_path(path)?;
    redlink_devtools::write_resource_report(
        &resources,
        mount,
        io::stdout().lock(),
    )?;
    Ok(())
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
