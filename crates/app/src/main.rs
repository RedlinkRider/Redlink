#![forbid(unsafe_code)]

mod automap;
mod cli;
mod controls;
mod frame_stats;
mod screen;
mod startup;

use std::io::{self, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use automap::{AutomapController, MARK_DIGITS};
use clap::Parser;
use cli::{Cli, LaunchRequest, normalize_legacy_args, report_count};
use controls::{InputState, RuntimeController, set_mouse_capture};
use frame_stats::FrameStats;
use redlink_engine::{
    CameraInput, HeightLimit, PlaneKind, PlayerSpawnError, RuntimeMapError,
    SceneError, ScenePlane, SceneVertex, SectorMovers, SimulationRate,
    SurfaceKind,
};
use redlink_render::{
    AdapterProbe, FrameStatus, HeightLimit as RenderHeightLimit,
    MaskedEdge as RenderMaskedEdge, NativeSurfaceTarget, RenderError, Renderer,
    SceneBatch as RenderSceneBatch, SceneColormap,
    SceneMaterial as RenderSceneMaterial, SceneUpload,
    SceneVertex as RenderSceneVertex, SurfaceKind as RenderSurfaceKind,
    SurfaceSize, TextureAnchor as RenderTextureAnchor, probe_adapters,
};
use redlink_resources::{
    LumpName, LumpNameError, MountId, ResourceError, ResourceStore,
};
use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;
use startup::{StartupScene, load_startup_scene};
use thiserror::Error;
use tracing::{error, info};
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
    if request.inspect_map_geometry {
        load_startup_scene(&request)?;
        return Ok(());
    }

    let startup_scene = load_startup_scene(&request)?;
    if request.iwad.is_none() {
        report_count(request.files.len(), "--file");
    }
    request.report_placeholders();
    run_window(startup_scene, request.noclip, request.frame_stats)
}

fn render_plane(plane: ScenePlane) -> Result<u32, AppError> {
    u32::try_from(plane.height_index())
        .map_err(|_| AppError::TooManyRenderPlanes)
}

fn render_vertex(vertex: &SceneVertex) -> Result<RenderSceneVertex, AppError> {
    Ok(RenderSceneVertex {
        position: vertex.position.to_array(),
        uv: vertex.uv,
        height_plane: render_plane(vertex.height.plane)?,
        height_limit: match vertex.height.limit {
            HeightLimit::None => RenderHeightLimit::None,
            HeightLimit::AtMost(plane) => {
                RenderHeightLimit::AtMost(render_plane(plane)?)
            }
            HeightLimit::AtLeast(plane) => {
                RenderHeightLimit::AtLeast(render_plane(plane)?)
            }
        },
        texture_anchor: vertex
            .texture_anchor
            .map(|anchor| {
                Ok::<_, AppError>(RenderTextureAnchor {
                    plane: render_plane(anchor.plane)?,
                    offset: anchor.offset,
                    texture_height: anchor.texture_height,
                })
            })
            .transpose()?,
        masked: vertex
            .masked
            .map(|edge| {
                let floor = |sector| {
                    render_plane(ScenePlane { sector, kind: PlaneKind::Floor })
                };
                Ok::<_, AppError>(RenderMaskedEdge {
                    floors: [floor(edge.sectors[0])?, floor(edge.sectors[1])?],
                    on_floor: edge.on_floor,
                    top_offset: edge.top_offset,
                    texture_height: edge.texture_height,
                    bottom: edge.bottom,
                })
            })
            .transpose()?,
        light_sector: u32::try_from(vertex.light.sector)
            .map_err(|_| AppError::TooManyRenderPlanes)?,
        surface: match vertex.light.surface {
            SurfaceKind::Wall => RenderSurfaceKind::Wall,
            SurfaceKind::DarkWall => RenderSurfaceKind::DarkWall,
            SurfaceKind::BrightWall => RenderSurfaceKind::BrightWall,
            SurfaceKind::Plane => RenderSurfaceKind::Plane,
            SurfaceKind::Sky => RenderSurfaceKind::Sky,
        },
        surface_id: vertex.owner.id(),
    })
}

fn run_window(
    startup: Option<StartupScene>,
    noclip: bool,
    measure_frames: bool,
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
    renderer.set_vsync(!measure_frames);
    renderer.set_gpu_timing(measure_frames);
    let mut frame_stats = measure_frames
        .then(|| FrameStats::new(Instant::now(), FRAME_STATS_INTERVAL));
    let mut visibility_samples = 0;
    let mut plane_heights = Vec::new();
    let aspect = window_aspect(&window);
    let mut sector_lights = Vec::new();
    let (scene, assets, mut runtime, mut automap) = match startup {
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
        let vertices = scene
            .vertices
            .iter()
            .map(render_vertex)
            .collect::<Result<Vec<_>, _>>()?;
        let materials: Vec<_> = assets
            .materials
            .iter()
            .map(|material| RenderSceneMaterial {
                width: u32::from(material.width),
                height: u32::from(material.height),
                texels: &material.texels,
            })
            .collect();
        let batches: Vec<_> = scene
            .batches
            .iter()
            .map(|batch| RenderSceneBatch {
                material: batch.material,
                first_index: batch.first_index,
                index_count: batch.index_count,
            })
            .collect();
        renderer.set_scene(SceneUpload {
            vertices: &vertices,
            indices: &scene.indices,
            materials: &materials,
            batches: &batches,
            plane_heights: &plane_heights,
            sector_lights: &sector_lights,
            colormap: SceneColormap {
                rows: assets.colormap_rows,
                pixels: &assets.colormap,
            },
        })?;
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
    let mouse = sdl.mouse();
    let mut input = InputState::default();
    if scene.is_some() {
        set_mouse_capture(&mouse, &window, &mut input, true);
    }
    let mut last_frame = Instant::now();
    let mut frame_heights = Vec::with_capacity(plane_heights.len());
    // Virtual-screen pictures placed last frame and this frame.
    let mut screen_sprites = Vec::new();
    let mut frame_sprites = Vec::new();
    let mut frame_lights = Vec::with_capacity(sector_lights.len());
    let mut batch_materials: Vec<usize> = scene
        .iter()
        .flat_map(|scene| scene.batches.iter().map(|batch| batch.material))
        .collect();
    let mut frame_materials = Vec::with_capacity(batch_materials.len());

    'running: loop {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => break 'running,
                Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    repeat: false,
                    ..
                } if input.mouse_captured => {
                    set_mouse_capture(&mouse, &window, &mut input, false);
                }
                Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    repeat: false,
                    ..
                } => break 'running,
                Event::KeyDown {
                    window_id,
                    scancode: Some(scancode),
                    repeat: false,
                    ..
                } if window_id == window.id() => {
                    if !automap
                        .as_mut()
                        .is_some_and(|automap| automap.set_key(scancode, true))
                    {
                        input.set_key(scancode, true);
                    }
                }
                Event::KeyUp {
                    window_id, scancode: Some(scancode), ..
                } if window_id == window.id() => {
                    if let Some(automap) = &mut automap {
                        automap.set_key(scancode, false);
                    }
                    input.set_key(scancode, false);
                }
                Event::MouseMotion { window_id, xrel, yrel, .. }
                    if window_id == window.id() && input.mouse_captured =>
                {
                    input.look_x += xrel;
                    input.look_y += yrel;
                }
                Event::MouseButtonDown { window_id, .. }
                    if window_id == window.id()
                        && scene.is_some()
                        && !input.mouse_captured =>
                {
                    set_mouse_capture(&mouse, &window, &mut input, true);
                }
                Event::Window {
                    window_id,
                    win_event: WindowEvent::CloseRequested,
                    ..
                } if window_id == window.id() => break 'running,
                Event::Window {
                    window_id,
                    win_event:
                        WindowEvent::PixelSizeChanged(_, _)
                        | WindowEvent::Resized(_, _)
                        | WindowEvent::Maximized
                        | WindowEvent::Restored,
                    ..
                } if window_id == window.id() => {
                    let (width, height) = window.size_in_pixels();
                    renderer.resize(SurfaceSize::new(width, height));
                }
                Event::Window {
                    window_id,
                    win_event: WindowEvent::FocusLost,
                    ..
                } if window_id == window.id() => {
                    input.focus_lost();
                    set_mouse_capture(&mouse, &window, &mut input, false);
                    last_frame = Instant::now();
                }
                Event::Window {
                    window_id,
                    win_event: WindowEvent::FocusGained,
                    ..
                } if window_id == window.id() => {
                    if input.focus_gained() {
                        set_mouse_capture(&mouse, &window, &mut input, true);
                    }
                    last_frame = Instant::now();
                }
                _ => {}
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
        if let Some(runtime) = &mut runtime {
            let use_requested = input.take_use_request();
            let camera = runtime.update(
                input.take_camera_input(),
                use_requested,
                elapsed,
            );
            renderer.set_camera(
                camera.position.to_array(),
                camera.forward.to_array(),
            )?;
            runtime.plane_heights(&mut frame_heights);
            if !frame_heights.is_empty() && frame_heights != plane_heights {
                renderer.set_plane_heights(&frame_heights)?;
                std::mem::swap(&mut plane_heights, &mut frame_heights);
                if let Some(automap) = &mut automap {
                    automap.mark_dirty();
                }
            }
            if let (Some(automap), Some((level, body))) =
                (&mut automap, runtime.player())
            {
                automap.update(
                    level,
                    body,
                    window.size_in_pixels(),
                    f64::from(elapsed),
                    &mut renderer,
                    &mut frame_sprites,
                )?;
            }
            if let Some(scene) = &scene {
                scene.batch_materials(
                    runtime.level_seconds(),
                    |line| runtime.switch_toggled(line),
                    &mut frame_materials,
                );
                if frame_materials != batch_materials {
                    renderer.set_batch_materials(&frame_materials)?;
                    std::mem::swap(&mut batch_materials, &mut frame_materials);
                }
            }
            runtime.sector_lights(&mut frame_lights);
            if !frame_lights.is_empty() && frame_lights != sector_lights {
                renderer.set_sector_lights(&frame_lights)?;
                std::mem::swap(&mut sector_lights, &mut frame_lights);
            }
        }

        if frame_sprites != screen_sprites {
            renderer.set_screen_sprites(&frame_sprites)?;
            std::mem::swap(&mut screen_sprites, &mut frame_sprites);
        }
        frame_sprites.clear();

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
