//! One view of a map drawn without a window.

use std::io::Write;

use redlink_engine::{
    LevelOptions, LineCrossing, MapPoint, PLAYER_EYE_HEIGHT, PlayerBody,
    SectorMovers, SimulationRate, World,
};
use redlink_render::mesh::{PlaneKind, WaterView};
use redlink_render::{
    CameraPose, Renderer, RendererSelection, SceneAssets, Screenshot,
    SurfaceSize,
};
use redlink_resources::{LumpName, ResourceStore};
use redlink_scene::{
    SectorColormaps, SkyFires, ThingFrame, WaterColormaps, WorldThingSprites,
    decode_level_assets, texture_scrolls, water_view,
};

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

/// Draws the world of `map` as seen from `view`, with no HUD.
pub fn render_snapshot(
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
    view: &SnapshotView,
) -> Result<Screenshot, DevToolError> {
    let mut level = load_level_scene(resources, map, options)?;
    let (level_tics, movers) = if view.steps.is_empty() {
        let movers =
            SectorMovers::new(&mut level.loaded.level, SimulationRate::DEFAULT);
        (movers.level_tics(), movers)
    } else {
        let player = PlayerBody::spawn(&level.loaded.level)
            .map_err(DevToolError::PlayerSpawn)?;
        let mut world = World::new(level.loaded.level, player);
        run_steps(&mut world, &view.steps);
        let movers = world.movers().clone();
        level.loaded.level = world.into_level();
        (movers.level_tics(), movers)
    };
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
    let SceneFrame {
        assets,
        plane_heights,
        sector_lights,
        sector_colormaps,
        mut sky_fires,
        water_view,
    } = upload_scene(&mut renderer, resources, &level, None, Some(&camera))?;
    let mut scrolls = Vec::new();
    texture_scrolls(&level.scene, &movers, water_view, &mut scrolls);
    renderer.set_texture_scrolls(&scrolls)?;
    renderer.set_sky_time(f64::from(level_tics) / 35.0);
    sky_fires.burn(level_tics, &mut renderer)?;
    let mut materials = Vec::new();
    level.scene.batch_materials(
        movers.level_seconds(),
        water_view,
        |line| movers.switch_toggled(line),
        |plane| match plane.kind {
            PlaneKind::Floor => runtime.floor_flat(plane.sector),
            PlaneKind::Ceiling => runtime.ceiling_flat(plane.sector),
        },
        &mut materials,
    );
    renderer.set_batch_materials(&materials)?;
    renderer.set_camera_pose(camera, level_tics)?;
    let mut things =
        WorldThingSprites::decode(resources, runtime, &level.palette);
    things.upload(&mut renderer, &assets)?;
    let colormaps = WaterColormaps::decode(
        resources,
        &level.loaded.map,
        runtime,
        &level.palette,
        &level.palettes,
    )?;
    if let Some(palette) = colormaps
        .at(runtime, &camera, water_view)
        .and_then(|colormap| colormaps.palettes(colormap)?.first())
    {
        let palette = match assets.view_palettes.first() {
            Some(level) => palette.with_sector_colormaps(level),
            None => palette.clone(),
        };
        renderer.set_palette(&palette.plain, &palette.lit)?;
    }
    things.sync(
        runtime,
        level_tics,
        ThingFrame {
            camera,
            view_tangents: renderer.scene_view_tangents(),
            water_view,
            plane_heights: &plane_heights,
            sector_lights: &sector_lights,
            sector_colormaps: &sector_colormaps,
            interpolation_alpha: 1.0,
        },
        &mut renderer,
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
    upload_scene(renderer, resources, level, Some(movers), None).map(|_| ())
}

struct SceneFrame {
    assets: SceneAssets,
    plane_heights: Vec<f32>,
    sector_lights: Vec<i32>,
    sector_colormaps: SectorColormaps,
    sky_fires: SkyFires,
    water_view: WaterView,
}

fn upload_scene(
    renderer: &mut Renderer<'_>,
    resources: &ResourceStore,
    level: &LevelScene,
    movers: Option<&SectorMovers>,
    camera: Option<&CameraPose>,
) -> Result<SceneFrame, DevToolError> {
    let runtime = &level.loaded.level;
    let mut assets = decode_level_assets(
        resources,
        &level.scene,
        &level.loaded.textures,
        &level.flats,
        &level.palette,
        &level.palettes,
    )?;
    let sky_fires = SkyFires::light(
        resources.sky_definitions(),
        &level.scene.materials,
        &mut assets,
    );
    let sector_colormaps = SectorColormaps::decode(
        resources,
        &level.loaded.map,
        runtime,
        &level.palette,
        &level.palettes,
        &mut assets,
    )?;
    let mut plane_heights = Vec::new();
    if let Some(movers) = movers {
        movers.interpolated_plane_heights(runtime, &mut plane_heights);
    } else {
        plane_heights.extend(runtime.sectors().flat_map(|sector| {
            [sector.floor_height as f32, sector.ceiling_height as f32]
        }));
    }
    let mut sector_lights: Vec<_> =
        runtime.sectors().map(|sector| sector.light_level).collect();
    let water_view = camera.map_or(WaterView::default(), |camera| {
        water_view(&level.scene, runtime, camera, &plane_heights)
    });
    level.scene.add_deep_water(
        water_view,
        &mut plane_heights,
        &mut sector_lights,
    );
    level.scene.set_sector_colormaps(
        sector_colormaps.first_rows(runtime),
        &mut sector_lights,
    );
    renderer.upload_map_scene(
        &level.scene,
        &assets,
        &plane_heights,
        &sector_lights,
    )?;
    if let Some(palette) = assets.view_palettes.first() {
        renderer.set_palette(&palette.plain, &palette.lit)?;
    }
    Ok(SceneFrame {
        assets,
        plane_heights,
        sector_lights,
        sector_colormaps,
        sky_fires,
        water_view,
    })
}

/// Runs `steps` with player one standing at its start, as the game's own
/// movers and line actions do.
fn run_steps(world: &mut World, steps: &[SnapshotStep]) {
    for &step in steps {
        match step {
            SnapshotStep::Tics(tics) => {
                for _ in 0..tics {
                    world.tick_without_player_movement();
                }
            }
            SnapshotStep::Cross(line) => {
                world.cross_line(LineCrossing { line, from_front: true });
            }
            SnapshotStep::Use(line) => {
                world.use_line_from_front(line);
            }
        }
    }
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
