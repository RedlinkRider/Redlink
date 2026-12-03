#![forbid(unsafe_code)]

mod automap;
mod cli;
mod controls;
mod events;
mod frame_stats;
mod frame_value;
mod scene_upload;
mod screen;
mod session;
mod startup;

use std::io::{self, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use automap::{AutomapController, MARK_DIGITS};
use clap::Parser;
use cli::{Cli, LaunchRequest, normalize_legacy_args, report_count};
use controls::{InputState, RuntimeController};
use events::{EventResponse, WindowInput};
use frame_stats::{FrameStats, StartupPhases};
use frame_value::FrameValue;
use redlink_engine::{
    CameraInput, PlayerSpawnError, RuntimeMapError, SceneError, SectorMovers,
    SimulationRate,
};
use redlink_render::{
    AdapterProbe, FrameStatus, NativeSurfaceTarget, RenderError, Renderer,
    SurfaceSize, probe_adapters,
};
use redlink_resources::{
    LumpName, LumpNameError, MountId, ResourceError, ResourceStore,
};
use scene_upload::upload_scene;
use session::Session;
use startup::{StartupScene, load_startup_scene};
use thiserror::Error;
use tracing::{error, info, warn};
use tracing_subscriber::fmt::Subscriber;

#[derive(Debug, Error)]
enum AppError {
    #[error(transparent)]
    Resource(#[from] ResourceError),
    #[error("--inspect-iwad requires an IWAD path")]
    MissingIwad,
    #[error("the newly mounted IWAD is unavailable in the resource store")]
    MountedIwadUnavailable,
    #[error("resource metadata is unavailable for directory entry {0}")]
    ResourceMetadataUnavailable(usize),
    #[error("the selected map {0} is not present in the mounted WADs")]
    MissingMap(String),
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
        load_startup_scene(&request, &mut phases)?;
        return Ok(());
    }

    let startup_scene = load_startup_scene(&request, &mut phases)?;
    if request.iwad.is_none() {
        report_count(request.files.len(), "--file");
    }
    request.report_placeholders();
    run_window(startup_scene, request.noclip, request.frame_stats, phases)
}

fn run_window(
    startup: Option<StartupScene>,
    noclip: bool,
    measure_frames: bool,
    mut phases: StartupPhases,
) -> Result<(), AppError> {
    let sdl = sdl3::init()
        .map_err(|error| platform_error("initialize SDL", error))?;
    let video = sdl
        .video()
        .map_err(|error| platform_error("initialize SDL video", error))?;
    let window = video
        .window("Redlink", 1280, 720)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .metal_view()
        .build()
        .map_err(|error| platform_error("create the Redlink window", error))?;
    let mut event_pump = sdl
        .event_pump()
        .map_err(|error| platform_error("create the SDL event pump", error))?;
    let (width, height) = window.size_in_pixels();
    let target =
        NativeSurfaceTarget::from_window(&window).map_err(RenderError::from)?;
    let mut renderer = Renderer::new(target, SurfaceSize::new(width, height))?;
    info!(adapter = %renderer.adapter(), "graphics adapter selected");
    // Measurements need frames that are not paced by the display.
    if !renderer.set_vsync(!measure_frames) {
        warn!(
            "this surface waits for the display refresh, so frame times may \
             be capped at the refresh rate; with Mesa GL, set vblank_mode=0"
        );
    }
    renderer.set_gpu_timing(measure_frames);
    phases.mark("window", Instant::now());
    let mut frame_stats = measure_frames
        .then(|| FrameStats::new(Instant::now(), FRAME_STATS_INTERVAL));
    let mut visibility_samples = 0;
    let mut plane_heights = Vec::new();
    let aspect = window_aspect(&window);
    let mut sector_lights = Vec::new();
    let (scene, assets, mut runtime, automap) = match startup {
        Some(startup) => {
            sector_lights.extend(
                startup.level.sectors().map(|sector| sector.light_level),
            );
            SectorMovers::new(&startup.level, SimulationRate::DEFAULT)
                .interpolated_plane_heights(&startup.level, &mut plane_heights);
            let initial_view = startup.scene.camera;
            let runtime = RuntimeController::new(
                startup.level,
                startup.player,
                initial_view,
                noclip,
            );
            let pictures =
                startup.pictures.upload(&mut renderer, &startup.palette)?;
            let digits = MARK_DIGITS.map(|name| {
                LumpName::parse(name).ok().and_then(|name| pictures.get(name))
            });
            let automap = runtime.player().and_then(|(level, body)| {
                AutomapController::new(
                    level,
                    body,
                    aspect,
                    startup.palette,
                    digits,
                )
            });
            (Some(startup.scene), Some(startup.assets), Some(runtime), automap)
        }
        None => (None, None, None, None),
    };
    if let (Some(scene), Some(assets)) = (scene.as_ref(), assets.as_ref()) {
        upload_scene(
            &mut renderer,
            scene,
            assets,
            &plane_heights,
            &sector_lights,
        )?;
        phases.mark("upload", Instant::now());
        if measure_frames {
            writeln!(
                io::stdout().lock(),
                "{phases}; scene: {} vertices, {} triangles, {} batches, \
                 {} clusters, {} materials",
                scene.vertices.len(),
                scene.indices.len() / 3,
                scene.batches.len(),
                scene.clusters.len(),
                scene.materials.len(),
            )?;
        }
        // Visible surfaces map automap lines; only a simulated player has
        // an automap.
        renderer.set_surface_visibility(automap.is_some());
        let camera = runtime
            .as_mut()
            .map(|runtime| runtime.update(CameraInput::default(), false, 0.0))
            .unwrap_or(scene.camera);
        renderer.set_camera(
            camera.position.to_array(),
            camera.forward.to_array(),
        )?;
    }
    let mut input = WindowInput {
        window: &window,
        mouse: sdl.mouse(),
        state: InputState::default(),
        capture_on_click: scene.is_some(),
    };
    if scene.is_some() {
        input.set_capture(true);
    }
    let mut last_frame = Instant::now();
    let mut session = Session {
        plane_heights: FrameValue::new(plane_heights),
        sector_lights: FrameValue::new(sector_lights),
        batch_materials: FrameValue::new(
            scene
                .iter()
                .flat_map(|scene| {
                    scene.batches.iter().map(|batch| batch.material)
                })
                .collect(),
        ),
        screen_sprites: FrameValue::new(Vec::new()),
        scene,
        runtime,
        automap,
    };

    'running: loop {
        for event in event_pump.poll_iter() {
            match input.handle_event(
                event,
                session.automap.as_mut(),
                &mut renderer,
            ) {
                EventResponse::Continue => {}
                EventResponse::FocusChanged => last_frame = Instant::now(),
                EventResponse::Quit => break 'running,
            }
        }

        let now = Instant::now();
        let frame_time = now.duration_since(last_frame);
        let elapsed = frame_time.as_secs_f32().min(0.1);
        last_frame = now;
        if let Some(summary) =
            frame_stats.as_mut().and_then(|stats| stats.record(now, frame_time))
        {
            let samples = renderer.visibility_samples();
            writeln!(
                io::stdout().lock(),
                "frame stats: {summary}; visibility samples: {}\n  {}",
                samples - visibility_samples,
                frame_stats::gpu_report(renderer.take_gpu_timings()),
            )?;
            visibility_samples = samples;
        }
        session.update(
            &mut input.state,
            elapsed,
            window.size_in_pixels(),
            &mut renderer,
        )?;

        let status = renderer.draw()?;
        if status == FrameStatus::Lost {
            let target = NativeSurfaceTarget::from_window(&window)
                .map_err(RenderError::from)?;
            renderer.recreate_surface(target)?;
        }
        if let Some(delay) = idle_frame_delay(status) {
            std::thread::sleep(delay);
        }
    }

    Ok(())
}

/// How often `--frame-stats` prints a summary.
const FRAME_STATS_INTERVAL: Duration = Duration::from_secs(5);

/// Frame width divided by height, or 1 for an empty window.
fn window_aspect(window: &sdl3::video::Window) -> f64 {
    let (width, height) = window.size_in_pixels();
    if width == 0 || height == 0 {
        1.0
    } else {
        f64::from(width) / f64::from(height)
    }
}

/// Pause between frames that could not be presented.
const IDLE_FRAME_DELAY: Duration = Duration::from_millis(16);

/// Returns how long to wait before the next frame when this one did not
/// reach the display.
///
/// Presentation normally paces the loop. A minimized, hidden or otherwise
/// unavailable surface returns immediately instead, and without a pause the
/// loop would spin a processor core for as long as the window stays that way.
fn idle_frame_delay(status: FrameStatus) -> Option<Duration> {
    match status {
        FrameStatus::Suspended | FrameStatus::Unavailable => {
            Some(IDLE_FRAME_DELAY)
        }
        FrameStatus::Presented
        | FrameStatus::Reconfigured
        | FrameStatus::Lost => None,
    }
}

fn platform_error(
    operation: &'static str,
    error: impl std::fmt::Display,
) -> AppError {
    AppError::Platform { operation, message: error.to_string() }
}

fn inspect_iwad(request: &LaunchRequest) -> Result<(), AppError> {
    let path = request.iwad.as_deref().ok_or(AppError::MissingIwad)?;
    let mut resources = ResourceStore::new();
    let mount = resources.mount_wad_path(path)?;
    let stdout = io::stdout();
    let mut output = stdout.lock();
    write_resource_report(&resources, mount, &mut output)
}

/// Writes the adapters a headless probe finds and the automatic choice.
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

fn main() -> ExitCode {
    if Subscriber::builder()
        .with_max_level(tracing::Level::WARN)
        .without_time()
        .with_target(false)
        .try_init()
        .is_err()
    {
        eprintln!("could not initialize diagnostics");
        return ExitCode::FAILURE;
    }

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

    match run(LaunchRequest::from(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(run_error) => {
            error!(error = %run_error, "Redlink could not complete the request");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
