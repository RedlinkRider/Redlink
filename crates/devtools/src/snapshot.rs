//! One view of a map drawn without a window.

use std::io::Write;

use redlink_engine::{
    LevelOptions, LineCrossing, MapPoint, PLAYER_EYE_HEIGHT, PlayerBody,
    RuntimeLevel, SectorMovers, SimulationRate,
};
use redlink_render::{
    CameraPose, Renderer, RendererSelection, SceneAssets, SceneSources,
    Screenshot, SurfaceSize,
};
use redlink_resources::{LumpName, ResourceStore};

use crate::DevToolError;
use crate::SnapshotStep;
use crate::level::{LevelScene, load_level_scene};
use crate::viewpoint::{SnapshotSize, ViewPoint};

/// The view a snapshot draws.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotView {
    pub at: ViewPoint,
    /// Facing in degrees, counterclockwise from east.
    pub angle_degrees: f64,
    /// Degrees above the horizon.
    pub pitch_degrees: f64,
    pub size: SnapshotSize,
    /// Horizontal field of view of a 4:3 view, in degrees.
    pub field_of_view_degrees: f32,
    pub renderer: RendererSelection,
    /// Run in order before drawing.
    pub steps: Vec<SnapshotStep>,
}

/// Draws the world of `map` as seen from `view`, with no HUD and no things.
pub fn render_snapshot(
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
    view: &SnapshotView,
) -> Result<Screenshot, DevToolError> {
    let mut level = load_level_scene(resources, map, options)?;
    let rate = SimulationRate::DEFAULT;
    let mut movers = SectorMovers::new(&mut level.loaded.level, rate);
    if !view.steps.is_empty() {
        run_steps(&mut level.loaded.level, &mut movers, &view.steps)?;
    }
    let runtime = &level.loaded.level;
    let eye = match view.at.z {
        Some(z) => z,
        None => {
            let point = MapPoint { x: view.at.x, y: view.at.y };
            let sector = runtime
                .point_sector(point)
                .ok()
                .and_then(|id| runtime.sector(id))
                .ok_or(DevToolError::OutsideMap)?;
            sector.floor_height + PLAYER_EYE_HEIGHT
        }
    };
    let yaw = view.angle_degrees.to_radians();
    let pitch = view.pitch_degrees.to_radians();
    let camera = CameraPose::from_map(view.at.x, view.at.y, eye, yaw, pitch)?;

    let mut renderer = Renderer::new_headless(
        SurfaceSize::new(view.size.width, view.size.height),
        view.renderer,
    )?;
    renderer.set_screen_blocks(12);
    renderer.set_field_of_view_degrees(view.field_of_view_degrees);
    upload_level(&mut renderer, resources, &level, &movers)?;
    renderer.set_camera(
        camera.position,
        camera.forward,
        movers.level_tics(),
    )?;
    Ok(renderer.screenshot()?)
}

/// Uploads `level` as it looks now, in the default palette.
pub(crate) fn upload_level(
    renderer: &mut Renderer<'_>,
    resources: &ResourceStore,
    level: &LevelScene,
    movers: &SectorMovers,
) -> Result<(), DevToolError> {
    let runtime = &level.loaded.level;
    let colormaps = resources.decode_game_colormaps()?;
    let assets = SceneAssets::decode(
        &level.scene,
        SceneSources {
            textures: &level.loaded.textures,
            flats: &level.flats,
            palette: &level.palette,
            palettes: &level.palettes,
            colormaps: &colormaps,
        },
    )?;
    let mut plane_heights = Vec::new();
    movers.interpolated_plane_heights(runtime, &mut plane_heights);
    let sector_lights: Vec<_> =
        runtime.sectors().map(|sector| sector.light_level).collect();
    renderer.upload_map_scene(
        &level.scene,
        &assets,
        &plane_heights,
        &sector_lights,
    )?;
    if let Some(palette) = assets.view_palettes.first() {
        renderer.set_palette(&palette.plain, &palette.lit)?;
    }
    Ok(())
}

/// Runs `steps` with player one standing at its start, as the game's own
/// movers and line actions do.
fn run_steps(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    steps: &[SnapshotStep],
) -> Result<(), DevToolError> {
    let mut player =
        PlayerBody::spawn(level).map_err(DevToolError::PlayerSpawn)?;
    let tic = SimulationRate::DEFAULT.step_seconds();
    for &step in steps {
        match step {
            SnapshotStep::Tics(tics) => {
                for _ in 0..tics {
                    movers.advance(level, Some(&mut player), tic);
                }
            }
            SnapshotStep::Cross(line) => {
                movers
                    .cross_line(level, LineCrossing { line, from_front: true });
            }
            SnapshotStep::Use(line) => {
                movers.use_line_from_front(level, line, &player);
            }
        }
    }
    Ok(())
}

/// Writes `screenshot` as an RGBA PNG.
pub fn write_png(
    screenshot: &Screenshot,
    output: impl Write,
) -> Result<(), DevToolError> {
    let mut encoder =
        png::Encoder::new(output, screenshot.width, screenshot.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&screenshot.rgba)?;
    writer.finish()?;
    Ok(())
}
