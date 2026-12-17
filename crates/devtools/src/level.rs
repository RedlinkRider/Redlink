//! Reports that load one map of the mounted WADs.

use std::io::Write;
use std::sync::Arc;

use redlink_engine::{
    LevelOptions, RuntimeLevel, changing_floor_surfaces, movable_sectors,
    scrolling_sides,
};
use redlink_render::mesh::{MapScene, TextureRules, build_map_scene};
use redlink_resources::{
    DecodedMap, FlatCatalog, LoadedMap, LumpName, Palette, PaletteSet,
    ResourceStore, WallTextureCatalog,
};

use crate::DevToolError;

/// A map of the mounted WADs started as a new game.
pub(crate) struct LoadedLevel {
    pub(crate) map: Arc<DecodedMap>,
    /// The wall textures the map names.
    pub(crate) textures: WallTextureCatalog,
    pub(crate) level: RuntimeLevel,
}

/// Loads `map` with `palette` and starts it as a new game.
pub(crate) fn start_level(
    resources: &ResourceStore,
    map: LumpName,
    palette: &Palette,
    options: LevelOptions,
) -> Result<LoadedLevel, DevToolError> {
    let LoadedMap { map, data, textures } =
        resources.load_map(map, palette, &mut |_| {})?;
    let level = RuntimeLevel::start(
        &data,
        &|name| textures.side_height(name),
        options,
        resources.base_iwad_profile().as_ref(),
    )?;
    Ok(LoadedLevel { map, textures, level })
}

fn load_level(
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
) -> Result<LoadedLevel, DevToolError> {
    let (_, palette) = resources.decode_game_palettes()?;
    start_level(resources, map, &palette, options)
}

/// A loaded level, its CPU scene and the resources the scene draws with.
pub(crate) struct LevelScene {
    pub(crate) loaded: LoadedLevel,
    pub(crate) scene: MapScene,
    pub(crate) flats: FlatCatalog,
    pub(crate) palette: Palette,
    pub(crate) palettes: PaletteSet,
}

pub(crate) fn load_level_scene(
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
) -> Result<LevelScene, DevToolError> {
    let (palettes, palette) = resources.decode_game_palettes()?;
    let loaded = start_level(resources, map, &palette, options)?;
    let flats = resources.decode_flats()?;
    let (animated, switches) =
        resources.decode_texture_definitions(loaded.level.profile())?;
    let scene = build_map_scene(
        &loaded.map,
        &loaded.textures,
        &flats,
        &movable_sectors(&loaded.level),
        &TextureRules::with_definitions(
            animated.as_deref(),
            switches.as_deref(),
        ),
        &scrolling_sides(&loaded.level),
        &changing_floor_surfaces(&loaded.level),
    )?;
    Ok(LevelScene { loaded, scene, flats, palette, palettes })
}

/// Builds the CPU scene of `map` and writes its plane geometry integrity.
/// The report does not establish visual correctness.
pub fn write_map_geometry_report(
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    let level = load_level_scene(resources, map, options)?;
    let report = &level.scene.diagnostics;
    writeln!(output, "Redlink map geometry report")?;
    writeln!(output, "map\t{}", map.as_str())?;
    writeln!(output, "subsectors\t{}", report.subsectors_total)?;
    writeln!(output, "closed_seg_chains\t{}", report.closed_seg_chains)?;
    writeln!(output, "bounded_bsp_cells\t{}", report.bounded_bsp_cells)?;
    writeln!(output, "rejected_bsp_cells\t{}", report.rejected_bsp_cells)?;
    writeln!(output, "valid_plane_polygons\t{}", report.valid_plane_polygons)?;
    writeln!(
        output,
        "invalid_plane_polygons\t{}",
        report.invalid_plane_polygons
    )?;
    writeln!(
        output,
        "mixed_sector_subsectors\t{}",
        report.mixed_sector_subsectors
    )?;
    writeln!(
        output,
        "rejected_bsp_cell_indices\t{:?}",
        report.rejected_bsp_cell_indices
    )?;
    writeln!(
        output,
        "invalid_plane_polygon_indices\t{:?}",
        report.invalid_plane_polygon_indices
    )?;
    writeln!(
        output,
        "mixed_sector_subsector_indices\t{:?}",
        report.mixed_sector_subsector_indices
    )?;
    Ok(())
}

/// Runs `tics` world tics of `map` with player one standing still at its
/// start, or at `at`, and writes one row per actor.
pub fn write_actor_sim_report(
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
    run: &crate::ActorSimRun,
    output: impl Write,
) -> Result<(), DevToolError> {
    let loaded = load_level(resources, map, options)?;
    crate::actor_sim::write_report(loaded.level, map.as_str(), run, output)
}

pub fn write_world_sim_report(
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
    run: &crate::world_sim::WorldSimRun,
    output: impl Write,
) -> Result<(), DevToolError> {
    let loaded = load_level(resources, map, options)?;
    crate::world_sim::write_report(loaded.level, map.as_str(), run, output)
}
