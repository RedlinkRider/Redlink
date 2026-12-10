#![forbid(unsafe_code)]

#[cfg(not(target_arch = "wasm32"))]
mod actor_sim;
mod automap;
#[cfg(not(target_arch = "wasm32"))]
mod cli;
mod controls;
mod frame_stats;
mod frame_value;
mod hud;
mod loading;
mod map_progression;
mod menu;
mod scene_upload;
mod screen;
mod session;
mod settings;
mod startup;
mod things;
mod ui;
mod weapon_sprite;
#[cfg(target_arch = "wasm32")]
// Experimental and runtime-untested; WebAssembly is not a v1.0.0 target.
mod web;
mod window;
mod wipe;

use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
#[cfg(not(target_arch = "wasm32"))]
use std::process::ExitCode;
#[cfg(not(target_arch = "wasm32"))]
use web_time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use clap::Parser;
#[cfg(not(target_arch = "wasm32"))]
use cli::{Cli, LaunchRequest, normalize_legacy_args};
#[cfg(not(target_arch = "wasm32"))]
use frame_stats::{FrameMeasurement, StartupPhases};
use redlink_engine::{PlayerSpawnError, RuntimeMapError};
use redlink_render::RenderError;
use redlink_render::mesh::SceneError;
#[cfg(not(target_arch = "wasm32"))]
use redlink_render::{AdapterProbe, GpuCullingMode, probe_adapters};
use redlink_resources::{LumpNameError, ResourceError};
#[cfg(not(target_arch = "wasm32"))]
use redlink_resources::{MountId, ResourceStore};
#[cfg(not(target_arch = "wasm32"))]
use startup::{inspect_actor_sim, inspect_map_geometry, load_startup_scene};
use thiserror::Error;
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
    #[error(
        "no supported IWAD adapter matched {0:?}; use --inspect-iwad to inspect its contents"
    )]
    UnsupportedIwad(String),
    #[error("IWAD did not produce a startup scene")]
    #[cfg(target_arch = "wasm32")]
    MissingStartupScene,
    /// Source: `D_DoomMain`.
    #[error("You cannot -file with the shareware version. Register!")]
    #[cfg(not(target_arch = "wasm32"))]
    SharewareFiles,
    #[error("the newly mounted IWAD is unavailable in the resource store")]
    MountedIwadUnavailable,
    #[error("resource metadata is unavailable for directory entry {0}")]
    #[cfg(not(target_arch = "wasm32"))]
    ResourceMetadataUnavailable(usize),
    #[error("the selected map {0} is not present in the mounted WADs")]
    MissingMap(String),
    #[error("runtime map {map:?} has no line at decoded index {line}")]
    MissingRuntimeLine { map: String, line: usize },
    #[error("required IWAD resource {0} is missing")]
    MissingStartupResource(&'static str),
    #[error("PLAYPAL contains no palettes")]
    EmptyPaletteSet,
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
    #[error("player-one start is not usable: {0:?}")]
    PlayerSpawn(PlayerSpawnError),
    #[error("map has too many sectors for the renderer's plane-height table")]
    TooManyRenderPlanes,
    #[error("COLORMAP has too many tables for the renderer")]
    TooManyColormaps,
}

#[cfg(not(target_arch = "wasm32"))]
fn run(request: LaunchRequest) -> Result<(), AppError> {
    if request.inspect_gpu {
        let backends = std::env::var("WGPU_BACKEND").ok();
        return write_gpu_report(
            &probe_adapters(),
            backends.as_deref(),
            io::stdout().lock(),
        );
    }
    if request.inspect_iwad {
        return inspect_iwad(&request);
    }
    let mut phases = StartupPhases::new(Instant::now());
    if request.inspect_map_geometry {
        inspect_map_geometry(&request, &mut phases)?;
        return Ok(());
    }
    if let Some(tics) = request.inspect_actor_sim {
        return inspect_actor_sim(&request, tics, &mut phases);
    }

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
    let stdout = io::stdout();
    let mut output = stdout.lock();
    write_resource_report(&resources, mount, &mut output)
}

/// Writes the adapters a headless probe finds and the automatic choice.
#[cfg(not(target_arch = "wasm32"))]
fn write_gpu_report(
    probe: &AdapterProbe,
    backends: Option<&str>,
    mut output: impl Write,
) -> Result<(), AppError> {
    writeln!(
        output,
        "Graphics adapters (WGPU_BACKEND={}):",
        backends.unwrap_or("unset")
    )?;
    if probe.adapters.is_empty() {
        writeln!(output, "  none found")?;
    }
    for (index, adapter) in probe.adapters.iter().enumerate() {
        writeln!(output, "  [{index}] {adapter}")?;
    }
    match probe.selected {
        Some(index) => writeln!(output, "Automatic selection: [{index}]")?,
        None => writeln!(output, "Automatic selection: no usable adapter")?,
    }
    writeln!(
        output,
        "A window surface can narrow the choice; the game logs its adapter."
    )?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn write_resource_report(
    resources: &ResourceStore,
    mount: MountId,
    mut output: impl Write,
) -> Result<(), AppError> {
    let source = resources
        .mount_source(mount)
        .ok_or(AppError::MountedIwadUnavailable)?;
    let kind =
        resources.mount_kind(mount).ok_or(AppError::MountedIwadUnavailable)?;
    let entries = resources
        .mount_entries(mount)
        .ok_or(AppError::MountedIwadUnavailable)?;
    let entry_count = entries.len();

    writeln!(output, "Redlink IWAD resource report")?;
    writeln!(output, "source\t{source:?}")?;
    writeln!(output, "kind\t{kind:?}")?;
    if let Some(profile) = resources.iwad_profile(mount) {
        writeln!(output, "profile\t{}\t{}", profile.id, profile.display_name)?;
    } else {
        writeln!(output, "profile\tunknown")?;
    }
    writeln!(output, "entries\t{entry_count}")?;
    writeln!(output, "index\tnamespace\tname\toriginal_name\tbytes")?;

    for id in entries {
        let entry = id.entry();
        let info = resources
            .info(id)
            .ok_or(AppError::ResourceMetadataUnavailable(entry))?;
        let original_name = resources
            .original_name(id)
            .ok_or(AppError::ResourceMetadataUnavailable(entry))?;
        writeln!(
            output,
            "{}\t{:?}\t{:?}\t{:?}\t{}",
            entry,
            info.namespace,
            info.name.as_str(),
            original_name,
            info.length
        )?;
    }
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
