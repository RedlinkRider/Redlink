#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::{ArgAction, Parser};
use redlink_engine::{
    CameraInput, MapScene, NoclipController, SceneError, SceneMaterialKind,
    build_map_scene,
};
use redlink_render::{
    FrameStatus, NativeSurfaceTarget, RenderError, Renderer,
    SceneBatch as RenderSceneBatch, SceneMaterial as RenderSceneMaterial,
    SceneVertex as RenderSceneVertex, SurfaceSize,
};
use redlink_resources::{
    LumpName, LumpNameError, MountId, Namespace, ResourceError, ResourceStore,
    RgbaImage,
};
use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::{Keycode, Scancode};
use thiserror::Error;
use tracing::{error, warn};
use tracing_subscriber::fmt::Subscriber;

#[derive(Debug, Parser)]
#[command(name = "redlink", version, about = "A modern Doom source port")]
struct Cli {
    /// Select the base-game IWAD.
    #[arg(long, value_name = "FILE")]
    iwad: Option<PathBuf>,

    /// Mount one or more add-on files in the supplied order.
    #[arg(long, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    file: Vec<PathBuf>,

    /// Start on a map, expressed as MAP or EPISODE MAP.
    #[arg(long, value_name = "MAP", num_args = 1..=2)]
    warp: Vec<String>,

    /// Select the starting skill level.
    #[arg(long, value_name = "1-5", value_parser = clap::value_parser!(u8).range(1..=5))]
    skill: Option<u8>,

    /// Use a specific configuration file.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Override the savegame directory.
    #[arg(long, value_name = "DIR")]
    save_dir: Option<PathBuf>,

    /// Disable all audio output.
    #[arg(long)]
    no_sound: bool,

    /// Disable music while retaining sound effects.
    #[arg(long)]
    no_music: bool,

    /// Increase diagnostic output; may be repeated.
    #[arg(long, action = ArgAction::Count)]
    verbose: u8,

    /// Load one or more DeHackEd patches in the supplied order.
    #[arg(long, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    deh: Vec<PathBuf>,

    /// Read additional launch arguments from a response file.
    #[arg(long, value_name = "FILE")]
    response: Option<PathBuf>,

    /// Record a demo to a file.
    #[arg(long, value_name = "FILE")]
    record: Option<PathBuf>,

    /// Play a demo file.
    #[arg(long, value_name = "FILE")]
    play_demo: Option<PathBuf>,

    /// Load a savegame file.
    #[arg(long, value_name = "FILE")]
    load_game: Option<PathBuf>,

    /// Start without monsters.
    #[arg(long)]
    no_monsters: bool,

    /// Enable monster respawning.
    #[arg(long)]
    respawn: bool,

    /// Enable fast-monster behavior.
    #[arg(long)]
    fast: bool,

    /// Select a rendering backend.
    #[arg(long, value_name = "BACKEND")]
    renderer: Option<String>,

    /// Parse, mount, and report the selected IWAD, then exit.
    #[arg(
        long,
        requires = "iwad",
        conflicts_with_all = [
            "file",
            "warp",
            "skill",
            "config",
            "save_dir",
            "no_sound",
            "no_music",
            "verbose",
            "deh",
            "response",
            "record",
            "play_demo",
            "load_game",
            "no_monsters",
            "respawn",
            "fast",
            "renderer"
        ]
    )]
    inspect_iwad: bool,

    /// Build map plane geometry without opening a window.
    #[arg(long, requires = "iwad", conflicts_with = "inspect_iwad")]
    inspect_map_geometry: bool,
}

#[derive(Debug)]
struct LaunchRequest {
    iwad: Option<PathBuf>,
    files: Vec<PathBuf>,
    warp: Vec<String>,
    skill: Option<u8>,
    config: Option<PathBuf>,
    save_dir: Option<PathBuf>,
    no_sound: bool,
    no_music: bool,
    verbosity: u8,
    deh: Vec<PathBuf>,
    response: Option<PathBuf>,
    record: Option<PathBuf>,
    play_demo: Option<PathBuf>,
    load_game: Option<PathBuf>,
    no_monsters: bool,
    respawn: bool,
    fast: bool,
    renderer: Option<String>,
    inspect_iwad: bool,
    inspect_map_geometry: bool,
}

impl From<Cli> for LaunchRequest {
    fn from(cli: Cli) -> Self {
        Self {
            iwad: cli.iwad,
            files: cli.file,
            warp: cli.warp,
            skill: cli.skill,
            config: cli.config,
            save_dir: cli.save_dir,
            no_sound: cli.no_sound,
            no_music: cli.no_music,
            verbosity: cli.verbose,
            deh: cli.deh,
            response: cli.response,
            record: cli.record,
            play_demo: cli.play_demo,
            load_game: cli.load_game,
            no_monsters: cli.no_monsters,
            respawn: cli.respawn,
            fast: cli.fast,
            renderer: cli.renderer,
            inspect_iwad: cli.inspect_iwad,
            inspect_map_geometry: cli.inspect_map_geometry,
        }
    }
}

impl LaunchRequest {
    fn report_placeholders(&self) {
        report_option(self.skill.is_some(), "--skill");
        report_option(self.config.is_some(), "--config");
        report_option(self.save_dir.is_some(), "--save-dir");
        report_option(self.no_sound, "--no-sound");
        report_option(self.no_music, "--no-music");
        report_option(self.verbosity > 0, "--verbose");
        report_count(self.deh.len(), "--deh");
        report_option(self.response.is_some(), "--response");
        report_option(self.record.is_some(), "--record");
        report_option(self.play_demo.is_some(), "--play-demo");
        report_option(self.load_game.is_some(), "--load-game");
        report_option(self.no_monsters, "--no-monsters");
        report_option(self.respawn, "--respawn");
        report_option(self.fast, "--fast");
        report_option(self.renderer.is_some(), "--renderer");
    }
}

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
}

fn run(request: LaunchRequest) -> Result<(), AppError> {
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
    run_window(startup_scene.as_ref())
}

fn load_startup_scene(
    request: &LaunchRequest,
) -> Result<Option<StartupScene>, AppError> {
    let Some(iwad) = request.iwad.as_deref() else {
        return Ok(None);
    };

    let mut resources = ResourceStore::new();
    resources.mount_wad_path(iwad)?;
    for file in &request.files {
        resources.mount_wad_path(file)?;
    }
    let map_name = select_map_name(&resources, &request.warp)?;
    let marker = resources
        .find_map(map_name)
        .ok_or_else(|| AppError::MissingMap(map_name.as_str().to_owned()))?;
    let map = resources.decode_map(marker)?;
    let textures = resources.decode_wall_textures()?;
    let flats = resources.decode_flats()?;
    let scene = build_map_scene(&map, &textures, &flats)?;
    warn!(
        total = scene.diagnostics.subsectors_total,
        closed_seg_chains = scene.diagnostics.closed_seg_chains,
        bounded_bsp_cells = scene.diagnostics.bounded_bsp_cells,
        rejected_bsp_cells = scene.diagnostics.rejected_bsp_cells,
        valid_plane_polygons = scene.diagnostics.valid_plane_polygons,
        invalid_plane_polygons = scene.diagnostics.invalid_plane_polygons,
        rejected_bsp_cell_indices = ?scene.diagnostics.rejected_bsp_cell_indices,
        invalid_plane_polygon_indices = ?scene.diagnostics.invalid_plane_polygon_indices,
        "map plane geometry integrity report; this does not establish visual correctness"
    );
    let palette_id = resources
        .find(Namespace::Global, LumpName::parse("PLAYPAL")?)
        .ok_or(AppError::MissingStartupResource("PLAYPAL"))?;
    let palettes = resources.decode_palette_set(palette_id)?;
    let palette =
        palettes.palettes().first().ok_or(AppError::EmptyPaletteSet)?;
    let materials = scene
        .materials
        .iter()
        .map(|material| {
            match material.kind {
                SceneMaterialKind::Wall => textures
                    .get(material.name)
                    .ok_or(SceneError::MissingWallTexture(material.name)),
                SceneMaterialKind::Flat => flats
                    .get(material.name)
                    .ok_or(SceneError::MissingFlat(material.name)),
            }
            .map(|image| image.to_rgba(palette))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(StartupScene { scene, materials }))
}

struct StartupScene {
    scene: MapScene,
    materials: Vec<RgbaImage>,
}

fn select_map_name(
    resources: &ResourceStore,
    warp: &[String],
) -> Result<LumpName, AppError> {
    let requested = match warp {
        [] => {
            let episode = LumpName::parse("E1M1")?;
            if resources.find_map(episode).is_some() {
                return Ok(episode);
            }
            "MAP01".to_owned()
        }
        [map]
            if map.to_ascii_uppercase().starts_with('E')
                || map.to_ascii_uppercase().starts_with("MAP") =>
        {
            map.to_ascii_uppercase()
        }
        [map] => match map.parse::<u8>() {
            Ok(number) => format!("MAP{number:02}"),
            Err(_) => map.to_ascii_uppercase(),
        },
        [episode, map] => format!("E{episode}M{map}"),
        _ => return Err(AppError::InvalidWarpArity),
    };
    LumpName::parse(&requested).map_err(AppError::from)
}

#[derive(Debug, Default)]
struct InputState {
    forward: bool,
    backward: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    look_x: f32,
    look_y: f32,
    mouse_captured: bool,
}

impl InputState {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set_key(&mut self, scancode: Scancode, pressed: bool) {
        match scancode {
            Scancode::W => self.forward = pressed,
            Scancode::S => self.backward = pressed,
            Scancode::A => self.left = pressed,
            Scancode::D => self.right = pressed,
            Scancode::Space => self.up = pressed,
            Scancode::LCtrl => self.down = pressed,
            _ => {}
        }
    }

    fn take_camera_input(&mut self) -> CameraInput {
        let input = CameraInput {
            forward: axis(self.forward, self.backward),
            strafe: axis(self.right, self.left),
            vertical: axis(self.up, self.down),
            yaw: -self.look_x * 0.0025,
            pitch: -self.look_y * 0.0025,
        };
        self.look_x = 0.0;
        self.look_y = 0.0;
        input
    }
}

fn axis(positive: bool, negative: bool) -> f32 {
    f32::from(u8::from(positive)) - f32::from(u8::from(negative))
}

fn set_mouse_capture(
    mouse: &sdl3::mouse::MouseUtil,
    window: &sdl3::video::Window,
    input: &mut InputState,
    captured: bool,
) {
    mouse.set_relative_mouse_mode(window, captured);
    mouse.show_cursor(!captured);
    input.mouse_captured = captured;
}

fn run_window(startup: Option<&StartupScene>) -> Result<(), AppError> {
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
    let scene = startup.map(|startup| &startup.scene);
    let mut controller =
        scene.map(|scene| NoclipController::new(scene.camera, 320.0));
    if let Some(startup) = startup {
        let scene = &startup.scene;
        let vertices: Vec<_> = scene
            .vertices
            .iter()
            .map(|vertex| RenderSceneVertex {
                position: vertex.position.to_array(),
                uv: vertex.uv,
            })
            .collect();
        let materials: Vec<_> = startup
            .materials
            .iter()
            .map(|material| RenderSceneMaterial {
                width: u32::from(material.width),
                height: u32::from(material.height),
                pixels: &material.pixels,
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
        renderer.set_scene(&vertices, &scene.indices, &materials, &batches)?;
        renderer.set_camera(
            scene.camera.position.to_array(),
            scene.camera.forward.to_array(),
        )?;
    }
    let mouse = sdl.mouse();
    let mut input = InputState::default();
    if scene.is_some() {
        set_mouse_capture(&mouse, &window, &mut input, true);
    }
    let mut last_frame = Instant::now();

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
                } if window_id == window.id() => input.set_key(scancode, true),
                Event::KeyUp {
                    window_id, scancode: Some(scancode), ..
                } if window_id == window.id() => input.set_key(scancode, false),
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
                    input.clear();
                    set_mouse_capture(&mouse, &window, &mut input, false);
                    last_frame = Instant::now();
                }
                Event::Window {
                    window_id,
                    win_event: WindowEvent::FocusGained,
                    ..
                } if window_id == window.id() => {
                    last_frame = Instant::now();
                }
                _ => {}
            }
        }

        let now = Instant::now();
        let elapsed = now.duration_since(last_frame).as_secs_f32().min(0.1);
        last_frame = now;
        if let Some(controller) = &mut controller {
            controller.update(input.take_camera_input(), elapsed);
            let camera = controller.camera();
            renderer.set_camera(
                camera.position.to_array(),
                camera.forward.to_array(),
            )?;
        }

        if renderer.draw()? == FrameStatus::Lost {
            let target = NativeSurfaceTarget::from_window(&window)
                .map_err(RenderError::from)?;
            renderer.recreate_surface(target)?;
        }
    }

    Ok(())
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

fn report_option(requested: bool, option: &'static str) {
    if requested {
        warn!(option, "launch option is not implemented yet");
    }
}

fn report_count(count: usize, option: &'static str) {
    if count > 0 {
        warn!(option, count, "launch option is not implemented yet");
    }
}

fn normalize_legacy_args(
    arguments: impl IntoIterator<Item = OsString>,
) -> impl Iterator<Item = OsString> {
    arguments.into_iter().map(|argument| {
        let normalized = match argument.to_str() {
            Some("-iwad") => "--iwad",
            Some("-file") => "--file",
            Some("-warp") => "--warp",
            Some("-skill") => "--skill",
            Some("-config") => "--config",
            Some("-savedir") => "--save-dir",
            Some("-nosound") => "--no-sound",
            Some("-nomusic") => "--no-music",
            Some("-deh") => "--deh",
            Some("-response") => "--response",
            Some("-record") => "--record",
            Some("-playdemo") => "--play-demo",
            Some("-loadgame") => "--load-game",
            Some("-nomonsters") => "--no-monsters",
            Some("-respawn") => "--respawn",
            Some("-fast") => "--fast",
            Some("-renderer") => "--renderer",
            _ => return argument,
        };
        OsString::from(normalized)
    })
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
