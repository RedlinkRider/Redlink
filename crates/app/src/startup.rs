//! Loading the startup map: resources, scene, level and player.

use redlink_engine::{
    CompatibilityProfile, LineAction, PlayerBody, RuntimeLevel, SkillLevel,
    changing_floor_surfaces, movable_sectors,
};
use redlink_render::mesh::{
    MapScene, SceneError, SceneMaterialKind, TextureRules, build_map_scene,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use web_time::Instant;

use redlink_resources::{
    ColormapSet, IndexedImage, IwadProfile, LumpName, MountId, Namespace,
    Palette, ResourceStore,
};
use tracing::warn;

use crate::automap::MARK_DIGITS;
#[cfg(not(target_arch = "wasm32"))]
use crate::cli::LaunchRequest;
use crate::frame_stats::StartupPhases;
#[cfg(not(target_arch = "wasm32"))]
use crate::loading::{LoadingComposition, doom};
use crate::{AppError, screen};

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn load_startup_scene(
    request: &LaunchRequest,
    phases: &mut StartupPhases,
    mut on_composition: impl FnMut(LoadingComposition),
) -> Result<Option<StartupScene>, AppError> {
    let Some(iwad) = request.iwad.as_deref() else {
        return Ok(None);
    };

    let mut resources = ResourceStore::new();
    let base = resources.mount_wad_path(iwad)?;
    require_iwad_adapter(&resources, base)?;
    let iwad_profile =
        resources.iwad_profile(base).ok_or(AppError::MountedIwadUnavailable)?;
    for file in &request.files {
        resources.mount_wad_path(file)?;
    }
    let map_name = select_map_name(&resources, &request.warp)?;
    if resources.find_map(map_name).is_some()
        && let Some(artwork) = doom::load(&resources, map_name)
    {
        on_composition(artwork);
    }
    load_mounted_startup_scene(
        &resources,
        iwad_profile,
        &request.warp,
        request.skill,
        phases,
    )
}

#[cfg(target_arch = "wasm32")]
pub(super) fn load_startup_scene_from_bytes(
    bytes: Vec<u8>,
    phases: &mut StartupPhases,
) -> Result<(StartupScene, ResourceStore), AppError> {
    let mut resources = ResourceStore::new();
    let base = resources.mount_wad_bytes("selected IWAD", bytes)?;
    require_iwad_adapter(&resources, base)?;
    let iwad_profile =
        resources.iwad_profile(base).ok_or(AppError::MountedIwadUnavailable)?;
    let startup = load_mounted_startup_scene(
        &resources,
        iwad_profile,
        &[],
        None,
        phases,
    )?
    .ok_or(AppError::MissingStartupScene)?;
    Ok((startup, resources))
}

#[cfg(target_arch = "wasm32")]
pub(super) fn load_new_game_from_resources(
    resources: &ResourceStore,
    episode: Option<u8>,
    skill: SkillLevel,
    phases: &mut StartupPhases,
) -> Result<StartupScene, AppError> {
    let warp = episode.map_or_else(
        || vec!["1".to_owned()],
        |episode| vec![episode.to_string(), "1".to_owned()],
    );
    let profile =
        resources.base_iwad_profile().ok_or(AppError::MissingStartupScene)?;
    load_mounted_startup_scene(
        resources,
        profile,
        &warp,
        Some(skill.number()),
        phases,
    )?
    .ok_or(AppError::MissingStartupScene)
}

fn require_iwad_adapter(
    resources: &ResourceStore,
    base: MountId,
) -> Result<(), AppError> {
    if resources.iwad_profile(base).is_some() {
        return Ok(());
    }
    let source =
        resources.mount_source(base).ok_or(AppError::MountedIwadUnavailable)?;
    Err(AppError::UnsupportedIwad(source.to_owned()))
}

fn load_mounted_startup_scene(
    resources: &ResourceStore,
    iwad_profile: IwadProfile,
    warp: &[String],
    skill: Option<u8>,
    phases: &mut StartupPhases,
) -> Result<Option<StartupScene>, AppError> {
    phases.mark("mount", Instant::now());
    let map_name = select_map_name(resources, warp)?;
    let episodes = available_episodes(resources);
    let marker = resources
        .find_map(map_name)
        .ok_or_else(|| AppError::MissingMap(map_name.as_str().to_owned()))?;
    let map = Arc::new(resources.decode_map(marker)?);
    phases.mark("map", Instant::now());
    // Compatibility selection (complevel and per-map metadata) is future
    // work. Until then, use vanilla Doom 1.9 action rules for classic maps.
    // Map-size limits are not part of this compatibility profile.
    let profile = CompatibilityProfile::DEFAULT.for_map(&map);
    let palette_id = resources
        .find(Namespace::Global, LumpName::parse("PLAYPAL")?)
        .ok_or(AppError::MissingStartupResource("PLAYPAL"))?;
    let palettes = resources.decode_palette_set(palette_id)?;
    let palette =
        palettes.palettes().first().ok_or(AppError::EmptyPaletteSet)?;
    let textures = resources.decode_wall_textures_for_map(&map, palette)?;
    let flats = resources.decode_flats()?;
    phases.mark("textures", Instant::now());
    let mut level =
        RuntimeLevel::from_decoded(Arc::clone(&map), profile, &textures)?;
    level.start_new_game(SkillLevel::from_number(skill.unwrap_or(3)));
    let player = PlayerBody::spawn(&level).map_err(AppError::PlayerSpawn)?;
    phases.mark("level", Instant::now());
    let mut scrolling_sides = BTreeMap::<usize, u32>::new();
    for (decoded, line) in map.linedefs().zip(level.lines()) {
        if let (Some(side), LineAction::ScrollWall { texels_per_tic }) =
            (decoded.front, line.special.action)
        {
            let rate = scrolling_sides.entry(side).or_default();
            *rate = rate.saturating_add(u32::from(texels_per_tic));
        }
    }
    let scene = build_map_scene(
        &map,
        &textures,
        &flats,
        &movable_sectors(&level),
        &texture_rules(resources, profile)?,
        &scrolling_sides,
        &changing_floor_surfaces(&level),
    )?;
    phases.mark("scene", Instant::now());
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
    let colormap_id = resources
        .find(Namespace::Global, LumpName::parse("COLORMAP")?)
        .ok_or(AppError::MissingStartupResource("COLORMAP"))?;
    let colormaps = resources.decode_colormaps(colormap_id)?;
    let materials = scene
        .materials
        .iter()
        .map(|material| {
            match material.kind {
                SceneMaterialKind::Wall | SceneMaterialKind::Sky => textures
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
    let mut picture_names = MARK_DIGITS
        .iter()
        .map(|name| LumpName::parse(name))
        .collect::<Result<Vec<_>, _>>()?;
    picture_names.extend(screen::font_glyph_names(resources));
    picture_names.extend(crate::hud::picture_names(resources));
    picture_names.extend(crate::menu::picture_names(iwad_profile));
    let pictures = screen::DecodedPictures::load(
        resources,
        &picture_names,
        palette,
        iwad_profile,
    );
    let world_things =
        crate::things::WorldThingSprites::decode(resources, &level, palette);
    phases.mark("assets", Instant::now());
    Ok(Some(StartupScene {
        scene,
        assets,
        level,
        player,
        episodes,
        palette: palette.clone(),
        iwad_profile,
        pictures,
        world_things,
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
    Ok(TextureRules::with_definitions(animated.as_deref(), switches.as_deref()))
}

/// A material as the renderer takes it: a palette index and a coverage
/// byte per texel.
pub(super) struct MaterialTexels {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) texels: Vec<u8>,
}

impl MaterialTexels {
    pub(super) fn from_image(image: &IndexedImage) -> Self {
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
pub(super) struct SceneAssets {
    pub(super) materials: Vec<MaterialTexels>,
    /// Row-major RGBA8 lit palette, 256 texels per colormap row.
    pub(super) colormap: Vec<u8>,
    pub(super) colormap_rows: u32,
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

pub(super) struct StartupScene {
    pub(super) scene: MapScene,
    pub(super) assets: SceneAssets,
    pub(super) level: RuntimeLevel,
    pub(super) player: PlayerBody,
    /// Episodic map sets expose their available episode start maps here.
    pub(super) episodes: Vec<u8>,
    pub(super) palette: Palette,
    pub(super) iwad_profile: IwadProfile,
    /// Virtual-screen pictures, uploaded once the renderer exists.
    pub(super) pictures: screen::DecodedPictures,
    /// Static Doom props and pickups decoded from map Things.
    pub(super) world_things: crate::things::WorldThingSprites,
}

fn available_episodes(resources: &ResourceStore) -> Vec<u8> {
    (1..=4)
        .filter(|episode| {
            let name = format!("E{episode}M1");
            LumpName::parse(&name)
                .ok()
                .is_some_and(|name| resources.find_map(name).is_some())
        })
        .collect()
}

pub(super) fn select_map_name(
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
