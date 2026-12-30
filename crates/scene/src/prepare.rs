//! Builds a level's mesh and decodes the artwork it needs.

use std::collections::{BTreeMap, BTreeSet};

use redlink_engine::{
    PlacedFlat, RuntimeLevel, RuntimeSectorId, ScrolledSurface, SectorMovers,
    changing_ceiling_surfaces, changing_floor_surfaces, movable_sectors,
    placed_flats, scrolling_surfaces, sky_transfers, translucent_lines,
};
use redlink_render::mesh::{
    MapScene, PlaneKind, SceneError, ScenePlane, ScrollingSurface, SkyTransfer,
    SurfaceTraits, TextureRules, TextureShift, WaterView, build_map_scene,
};
use redlink_render::{RenderError, SceneAssets, SceneSources};
use redlink_resources::{
    DecodedMap, FlatCatalog, LumpName, Palette, PaletteSet, ResourceError,
    ResourceStore, SkyKind, WallTextureCatalog,
};
use thiserror::Error;

use crate::sector_colormaps::names_sector_colormaps;
use tracing::warn;

/// The flat that stands for the sky, which some WADs do not hold.
const SKY_FLAT: &str = "F_SKY1";

/// A map or its artwork could not be prepared for rendering.
#[derive(Debug, Error)]
pub enum ScenePreparationError {
    #[error(transparent)]
    /// Resource lookup or decoding failed.
    Resource(#[from] ResourceError),
    #[error(transparent)]
    /// Map mesh construction failed.
    Mesh(#[from] SceneError),
    #[error(transparent)]
    /// Artwork decoding or renderer asset validation failed.
    Artwork(#[from] RenderError),
}

/// Builds a CPU mesh from the decoded map and the level's compatibility rules.
///
/// Use the level built from this map and catalogs from the same mounted
/// resources. The caller must ensure they correspond. This stage builds
/// CPU data without submitting GPU work. See the [crate example](crate).
///
/// # Errors
///
/// Returns a resource error for malformed animation or switch definitions
/// and a mesh error for unsupported geometry or missing materials.
pub fn build_level_mesh(
    resources: &ResourceStore,
    map: &DecodedMap,
    level: &RuntimeLevel,
    textures: &WallTextureCatalog,
    flats: &FlatCatalog,
) -> Result<MapScene, ScenePreparationError> {
    log_unknown_flats(map, textures, flats);
    let animated = resources.decode_animated_definitions(level.profile())?;
    let switches = resources.decode_switch_pairs(level.profile(), textures)?;
    Ok(build_map_scene(
        map,
        textures,
        flats,
        &TextureRules::with_definitions(animated.as_deref(), switches),
        &SurfaceTraits {
            translucent: translucent_walls(resources, map, level),
            sky_texture: resources.map_sky(map.name()),
            sky_flats: sky_flats(resources, textures),
            ..surface_traits(level)
        },
    )?)
}

/// Logs the names of floors and ceilings that are neither a flat nor a texture.
fn log_unknown_flats(
    map: &DecodedMap,
    textures: &WallTextureCatalog,
    flats: &FlatCatalog,
) {
    let unknown: BTreeSet<_> = map
        .sectors()
        .flat_map(|sector| [sector.floor_flat, sector.ceiling_flat])
        .flatten()
        .filter(|&name| {
            name.as_str() != SKY_FLAT
                && flats.get(name).is_none()
                && textures.height(name).is_none()
        })
        .collect();
    for flat in unknown {
        warn!(
            map = map.name(),
            %flat,
            "no such flat; leaving out the floors and ceilings that name it"
        );
    }
}

/// The flats that `SKYDEFS` makes a sky, with their textures. Leaves out those
/// whose texture is missing. Logs all textures of skies that are.
fn sky_flats(
    resources: &ResourceStore,
    textures: &WallTextureCatalog,
) -> BTreeMap<LumpName, LumpName> {
    let skies = resources.sky_definitions();
    for sky in &skies.skies {
        let front = match &sky.kind {
            SkyKind::Foreground(front) => Some(front.texture),
            SkyKind::Plain | SkyKind::Fire(_) => None,
        };
        for texture in [Some(sky.back.texture), front].into_iter().flatten() {
            if textures.height(texture).is_none() {
                warn!(%texture, "SKYDEFS: no such texture for a sky");
            }
        }
    }
    let mut flats = skies.flats.clone();
    flats.retain(|flat, texture| {
        let found = textures.height(*texture).is_some();
        if !found {
            warn!(%flat, %texture, "SKYDEFS: no such texture for this flat");
        }
        found
    });
    flats
}

/// What the lines and sectors of a level can do to its surfaces.
fn surface_traits(level: &RuntimeLevel) -> SurfaceTraits {
    let scrolling = scrolling_surfaces(level).into_iter().map(drawn_surface);
    SurfaceTraits {
        moving: movable_sectors(level),
        changing_planes: changing_planes(level),
        scrolling: scrolling.collect(),
        placed: placed_planes(level),
        borrowed_lights: borrowed_lights(level),
        sector_colormaps: names_sector_colormaps(level),
        skies: sky_transfers(level)
            .into_iter()
            .map(|(sector, sky)| {
                let redlink_engine::SkyTransfer { sidedef, mirrored } = sky;
                (sector.index(), SkyTransfer { sidedef, mirrored })
            })
            .collect(),
        deep_water: level
            .deep_water()
            .map(|(sector, control)| (sector.index(), control.index()))
            .collect(),
        ..SurfaceTraits::default()
    }
}

/// The lines whose middle texture is translucent, and the tables of mixed
/// colors that the lines behind it name. Source: Boom's line 260.
fn translucent_walls(
    resources: &ResourceStore,
    map: &DecodedMap,
    level: &RuntimeLevel,
) -> BTreeMap<usize, Option<LumpName>> {
    let lines = translucent_lines(level);
    if lines.is_empty() {
        return BTreeMap::new();
    }
    let sidedefs: Vec<_> = map.sidedefs().collect();
    let table = |sidedef: usize| {
        let name = sidedefs.get(sidedef)?.middle?;
        resources.is_mixing_table(name).then_some(name)
    };
    let named = |(line, sidedef): (usize, Option<usize>)| {
        (line, sidedef.and_then(table))
    };
    lines.into_iter().map(named).collect()
}

/// The floors and ceilings that lines shift or turn the flat of.
fn placed_planes(level: &RuntimeLevel) -> BTreeMap<ScenePlane, TextureShift> {
    placed_flats(level)
        .into_iter()
        .flat_map(|(sector, [floor, ceiling])| {
            let sector = sector.index();
            [
                (ScenePlane { sector, kind: PlaneKind::Floor }, floor),
                (ScenePlane { sector, kind: PlaneKind::Ceiling }, ceiling),
            ]
        })
        .filter(|(_, flat)| *flat != PlacedFlat::default())
        .map(|(plane, PlacedFlat { offset, angle })| {
            (plane, TextureShift { offset, angle })
        })
        .collect()
}

/// The sector whose light each plane borrows, for those that do.
fn borrowed_lights(level: &RuntimeLevel) -> BTreeMap<ScenePlane, usize> {
    let mut lights = BTreeMap::new();
    for (sector, light) in level.borrowed_lights() {
        for (kind, source) in [
            (PlaneKind::Floor, light.floor),
            (PlaneKind::Ceiling, light.ceiling),
        ] {
            let plane = ScenePlane { sector: sector.index(), kind };
            lights.extend(source.map(|source| (plane, source.index())));
        }
    }
    lights
}

/// Writes how far each texture of `scene` has scrolled, for
/// [`Renderer::set_texture_scrolls`]. `scene` must be the mesh of the level
/// these movers belong to, and `view` the camera's. See the [crate example](crate).
///
/// [`Renderer::set_texture_scrolls`]: redlink_render::Renderer::set_texture_scrolls
pub fn texture_scrolls(
    scene: &MapScene,
    movers: &SectorMovers,
    view: WaterView,
    out: &mut Vec<TextureShift>,
) {
    let offsets = movers
        .scroll_offsets()
        .map(|(surface, offset)| (drawn_surface(surface), offset));
    scene.texture_scrolls(offsets, view, out);
}

fn drawn_surface(surface: ScrolledSurface) -> ScrollingSurface {
    let plane = |sector: RuntimeSectorId, kind| {
        ScrollingSurface::Plane(ScenePlane { sector: sector.index(), kind })
    };
    match surface {
        ScrolledSurface::Side(side) => ScrollingSurface::Side(side),
        ScrolledSurface::Floor(sector) => plane(sector, PlaneKind::Floor),
        ScrolledSurface::Ceiling(sector) => plane(sector, PlaneKind::Ceiling),
    }
}

/// The planes of a level whose flat can change during play.
fn changing_planes(level: &RuntimeLevel) -> BTreeSet<ScenePlane> {
    let of_kind = |sectors: BTreeSet<usize>, kind| {
        sectors.into_iter().map(move |sector| ScenePlane { sector, kind })
    };
    let floors = of_kind(changing_floor_surfaces(level), PlaneKind::Floor);
    let ceilings =
        of_kind(changing_ceiling_surfaces(level), PlaneKind::Ceiling);
    floors.chain(ceilings).collect()
}

/// Decodes the indexed materials, palettes and colormap for a prepared mesh.
///
/// Use the same catalogs as [`build_level_mesh`]. See the [crate example](crate).
///
/// # Errors
///
/// Returns an error if the colormap or a material required by the mesh
/// cannot be decoded, or if the colormap row count exceeds the renderer's
/// index range.
pub fn decode_level_assets(
    resources: &ResourceStore,
    scene: &MapScene,
    textures: &WallTextureCatalog,
    flats: &FlatCatalog,
    palette: &Palette,
    palettes: &PaletteSet,
) -> Result<SceneAssets, ScenePreparationError> {
    let colormaps = resources.decode_game_colormaps()?;
    Ok(SceneAssets::decode(
        scene,
        SceneSources {
            textures,
            flats,
            palette,
            palettes,
            colormaps: &colormaps,
            resources,
        },
    )?)
}
