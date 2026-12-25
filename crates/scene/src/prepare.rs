//! Builds a level's mesh and decodes the artwork it needs.

use std::collections::BTreeSet;

use redlink_engine::{
    RuntimeLevel, changing_ceiling_surfaces, changing_floor_surfaces,
    movable_sectors, scrolling_sides,
};
use redlink_render::mesh::{
    MapScene, PlaneKind, SceneError, ScenePlane, TextureRules, build_map_scene,
};
use redlink_render::{RenderError, SceneAssets, SceneSources};
use redlink_resources::{
    DecodedMap, FlatCatalog, Palette, PaletteSet, ResourceError, ResourceStore,
    WallTextureCatalog,
};
use thiserror::Error;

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
    let animated = resources.decode_animated_definitions(level.profile())?;
    let switches = resources.decode_switch_pairs(level.profile(), textures)?;
    Ok(build_map_scene(
        map,
        textures,
        flats,
        &movable_sectors(level),
        &TextureRules::with_definitions(animated.as_deref(), switches),
        &scrolling_sides(level),
        &changing_planes(level),
    )?)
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
        },
    )?)
}
