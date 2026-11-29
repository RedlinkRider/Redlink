#![forbid(unsafe_code)]

mod automap;
mod frame_stats;
mod screen;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use automap::{AutomapController, MARK_DIGITS};
use clap::{ArgAction, Parser};
use frame_stats::FrameStats;
use redlink_engine::{
    Camera, CameraInput, CompatibilityProfile, HeightLimit, MapScene,
    NoclipController, PlaneKind, PlayerBody, PlayerCommand, PlayerSpawnError,
    RuntimeLevel, RuntimeMapError, SceneError, SceneMaterialKind, ScenePlane,
    SceneVertex, SectorMovers, SimulationRate, SurfaceKind, TextureRules,
    UseOutcome, build_map_scene, movable_sectors,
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
    ColormapSet, IndexedImage, LumpName, LumpNameError, MountId, Namespace,
    Palette, ResourceError, ResourceStore,
};
use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::{Keycode, Scancode};
use thiserror::Error;
use tracing::{error, info, warn};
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

    /// Use free-flight camera controls instead of player collision.
    #[arg(long)]
    noclip: bool,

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
            "renderer",
            "noclip"
        ]
    )]
    inspect_iwad: bool,

    /// Build map plane geometry without opening a window.
    #[arg(long, requires = "iwad", conflicts_with = "inspect_iwad")]
    inspect_map_geometry: bool,

    /// Print frame-time statistics every five seconds, with vsync off.
    #[arg(long, conflicts_with_all = ["inspect_iwad", "inspect_map_geometry"])]
    frame_stats: bool,

    /// Report the graphics adapters available without a window, then exit.
    #[arg(long, conflicts_with_all = ["inspect_iwad", "inspect_map_geometry"])]
    inspect_gpu: bool,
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
    noclip: bool,
    inspect_iwad: bool,
    inspect_map_geometry: bool,
    inspect_gpu: bool,
    frame_stats: bool,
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
            noclip: cli.noclip,
            inspect_iwad: cli.inspect_iwad,
            inspect_map_geometry: cli.inspect_map_geometry,
            inspect_gpu: cli.inspect_gpu,
            frame_stats: cli.frame_stats,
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
    // Compatibility selection (complevel, per-map detection) is future
    // work; the default profile admits classic and generalized specials.
    let profile = CompatibilityProfile::DEFAULT.for_map(&map);
    let level = RuntimeLevel::from_decoded(&map, profile)?;
    let player = PlayerBody::spawn(&level).map_err(AppError::PlayerSpawn)?;
    let textures = resources.decode_wall_textures()?;
    let flats = resources.decode_flats()?;
    let scene = build_map_scene(
        &map,
        &textures,
        &flats,
        &movable_sectors(&level),
        &texture_rules(&resources, profile)?,
    )?;
    warn!(
        total = scene.diagnostics.subsectors_total,
        closed_seg_chains = scene.diagnostics.closed_seg_chains,
        bounded_bsp_cells = scene.diagnostics.bounded_bsp_cells,
        rejected_bsp_cells = scene.diagnostics.rejected_bsp_cells,
        valid_plane_polygons = scene.diagnostics.valid_plane_polygons,
        invalid_plane_polygons = scene.diagnostics.invalid_plane_polygons,
        mixed_sector_subsectors = scene.diagnostics.mixed_sector_subsectors,
        rejected_bsp_cell_indices = ?scene.diagnostics.rejected_bsp_cell_indices,
        invalid_plane_polygon_indices = ?scene.diagnostics.invalid_plane_polygon_indices,
        mixed_sector_subsector_indices = ?scene.diagnostics.mixed_sector_subsector_indices,
        "map plane geometry integrity report; this does not establish visual correctness"
    );
    let palette_id = resources
        .find(Namespace::Global, LumpName::parse("PLAYPAL")?)
        .ok_or(AppError::MissingStartupResource("PLAYPAL"))?;
    let palettes = resources.decode_palette_set(palette_id)?;
    let palette =
        palettes.palettes().first().ok_or(AppError::EmptyPaletteSet)?;
    let colormap_id = resources
        .find(Namespace::Global, LumpName::parse("COLORMAP")?)
        .ok_or(AppError::MissingStartupResource("COLORMAP"))?;
    let colormaps = resources.decode_colormaps(colormap_id)?;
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
            .map(MaterialTexels::from_image)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let assets = SceneAssets {
        materials,
        colormap_rows: u32::try_from(colormaps.maps().len())
            .map_err(|_| AppError::TooManyColormaps)?,
        colormap: lit_palette(palette, &colormaps),
    };
    let picture_names = MARK_DIGITS
        .iter()
        .map(|name| LumpName::parse(name))
        .collect::<Result<Vec<_>, _>>()?;
    let pictures = screen::DecodedPictures::load(&resources, &picture_names);
    Ok(Some(StartupScene {
        scene,
        assets,
        level,
        player,
        palette: palette.clone(),
        pictures,
    }))
}

/// Animated ranges and switch pairs for `profile`: Boom's definition lumps
/// where the profile reads them and they are mounted, else the classic
/// lists.
fn texture_rules(
    resources: &ResourceStore,
    profile: CompatibilityProfile,
) -> Result<TextureRules, AppError> {
    if !profile.has_texture_definition_lumps() {
        return Ok(TextureRules::classic());
    }
    let find = |name| {
        Ok::<_, AppError>(
            resources.find(Namespace::Global, LumpName::parse(name)?),
        )
    };
    let animated = find("ANIMATED")?
        .map(|id| resources.decode_animated(id))
        .transpose()?;
    let switches = find("SWITCHES")?
        .map(|id| resources.decode_switches(id))
        .transpose()?;
    Ok(TextureRules::for_profile(
        profile,
        animated.as_deref(),
        switches.as_deref(),
    ))
}

/// A material as the renderer takes it: a palette index and a coverage
/// byte per texel.
struct MaterialTexels {
    width: u16,
    height: u16,
    texels: Vec<u8>,
}

impl MaterialTexels {
    fn from_image(image: &IndexedImage) -> Self {
        Self {
            width: image.width,
            height: image.height,
            texels: image
                .pixels
                .iter()
                .zip(&image.coverage)
                .flat_map(|(index, coverage)| [*index, *coverage])
                .collect(),
        }
    }
}

/// Renderer inputs decoded from resources for one scene.
struct SceneAssets {
    materials: Vec<MaterialTexels>,
    /// Row-major RGBA8 lit palette, 256 texels per colormap row.
    colormap: Vec<u8>,
    colormap_rows: u32,
}

/// Colours every palette index takes under every colormap, as RGBA8 rows.
fn lit_palette(palette: &Palette, colormaps: &ColormapSet) -> Vec<u8> {
    colormaps
        .maps()
        .iter()
        .flatten()
        .flat_map(|index| {
            let [red, green, blue] = palette.color(*index);
            [red, green, blue, 255]
        })
        .collect()
}

struct StartupScene {
    scene: MapScene,
    assets: SceneAssets,
    level: RuntimeLevel,
    player: PlayerBody,
    palette: Palette,
    /// Virtual-screen pictures, uploaded once the renderer exists.
    pictures: screen::DecodedPictures,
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
    /// A use press not yet consumed; holding the key does not repeat it.
    use_requested: bool,
    look_x: f32,
    look_y: f32,
    mouse_captured: bool,
    /// Focus was lost while the mouse was captured, so capture resumes when
    /// focus returns. Releasing the mouse with Escape does not set this.
    resume_capture: bool,
}

impl InputState {
    /// Drops held keys and pending look input for a focus loss, remembering
    /// whether the mouse was captured. The caller releases the capture.
    fn focus_lost(&mut self) {
        *self = Self {
            mouse_captured: self.mouse_captured,
            resume_capture: self.resume_capture || self.mouse_captured,
            ..Self::default()
        };
    }

    /// Reports, once, whether a capture dropped by focus loss should resume.
    fn focus_gained(&mut self) -> bool {
        std::mem::take(&mut self.resume_capture)
    }

    fn set_key(&mut self, scancode: Scancode, pressed: bool) {
        match scancode {
            Scancode::W => self.forward = pressed,
            Scancode::S => self.backward = pressed,
            Scancode::A => self.left = pressed,
            Scancode::D => self.right = pressed,
            Scancode::Space => {
                self.up = pressed;
                self.use_requested |= pressed;
            }
            Scancode::E => self.use_requested |= pressed,
            Scancode::LCtrl => self.down = pressed,
            _ => {}
        }
    }

    fn take_use_request(&mut self) -> bool {
        std::mem::take(&mut self.use_requested)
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

/// App-owned presentation adapter around either gameplay or developer controls.
enum RuntimeController {
    Player {
        level: Box<RuntimeLevel>,
        movers: Box<SectorMovers>,
        body: PlayerBody,
        view: Camera,
        pitch: f32,
    },
    Noclip(NoclipController),
}

impl RuntimeController {
    fn new(
        level: RuntimeLevel,
        body: PlayerBody,
        initial_view: Camera,
        noclip: bool,
    ) -> Self {
        let initial_view = camera_from_player(body, initial_view, 0.0);
        if noclip {
            Self::Noclip(NoclipController::new(initial_view, 320.0))
        } else {
            let movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
            Self::Player {
                level: Box::new(level),
                movers: Box::new(movers),
                body,
                view: initial_view,
                pitch: 0.0,
            }
        }
    }

    fn update(
        &mut self,
        input: CameraInput,
        use_requested: bool,
        elapsed_seconds: f32,
    ) -> Camera {
        match self {
            Self::Noclip(controller) => {
                controller.update(input, elapsed_seconds);
                controller.camera()
            }
            Self::Player { level, movers, body, view, pitch } => {
                let elapsed = f64::from(elapsed_seconds);
                body.update(
                    level,
                    PlayerCommand {
                        forward: f64::from(input.forward),
                        strafe: f64::from(input.strafe),
                        yaw_delta_radians: f64::from(input.yaw),
                    },
                    elapsed,
                );
                if use_requested {
                    report_use(movers.use_line(level, body));
                }
                movers.advance(level, Some(body), elapsed);
                *pitch = (*pitch + input.pitch)
                    .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
                *view = camera_from_player(*body, *view, *pitch);
                *view
            }
        }
    }

    /// The level and player body, when a player is simulated.
    fn player(&self) -> Option<(&RuntimeLevel, &PlayerBody)> {
        match self {
            Self::Player { level, body, .. } => Some((level, body)),
            Self::Noclip(_) => None,
        }
    }

    /// Writes current render plane heights; noclip leaves them unchanged.
    fn plane_heights(&self, out: &mut Vec<f32>) {
        if let Self::Player { level, movers, .. } = self {
            movers.interpolated_plane_heights(level, out);
        }
    }

    /// Simulated level time; noclip runs no simulation and stays at zero.
    fn level_seconds(&self) -> f64 {
        match self {
            Self::Player { movers, .. } => movers.level_seconds(),
            Self::Noclip(_) => 0.0,
        }
    }

    /// Whether a press has exchanged the switch texture of a linedef.
    fn switch_toggled(&self, line: usize) -> bool {
        match self {
            Self::Player { movers, .. } => movers.switch_toggled(line),
            Self::Noclip(_) => false,
        }
    }

    /// Writes current sector light levels; noclip leaves them unchanged.
    fn sector_lights(&self, out: &mut Vec<i32>) {
        if let Self::Player { level, .. } = self {
            out.clear();
            out.extend(level.sectors().map(|sector| sector.light_level));
        }
    }
}

fn report_use(outcome: UseOutcome) {
    match outcome {
        UseOutcome::Locked { line } => {
            warn!(line, "keyed doors are not implemented yet");
        }
        UseOutcome::Unsupported { line, special } => {
            warn!(line, special, "line special is not implemented yet");
        }
        UseOutcome::Unknown { line, special } => {
            warn!(
                line,
                special, "line special is not defined by the active rules"
            );
        }
        _ => {}
    }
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

fn camera_from_player(
    body: PlayerBody,
    mut view: Camera,
    pitch: f32,
) -> Camera {
    let (position, eye_height) = body.eye_position();
    let Some((camera_position, camera_forward)) = player_view_pose(
        position.x,
        position.y,
        eye_height,
        body.yaw_radians(),
        pitch,
    ) else {
        return view;
    };
    view.position = camera_position.into();
    view.forward = camera_forward.into();
    view
}

fn player_view_pose(
    map_x: f64,
    map_y: f64,
    eye_height: f64,
    yaw_radians: f64,
    pitch: f32,
) -> Option<([f32; 3], [f32; 3])> {
    let pitch = f64::from(pitch);
    let horizontal = pitch.cos();
    Some((
        [render_f32(map_x)?, render_f32(eye_height)?, render_f32(-map_y)?],
        [
            render_f32(yaw_radians.cos() * horizontal)?,
            render_f32(pitch.sin())?,
            render_f32(-yaw_radians.sin() * horizontal)?,
        ],
    ))
}

fn render_f32(value: f64) -> Option<f32> {
    (value.is_finite()
        && value >= f64::from(f32::MIN)
        && value <= f64::from(f32::MAX))
    .then_some(value as f32)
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
