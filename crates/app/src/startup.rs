//! Loading the startup map: resources, scene, level and player.

use redlink_definitions::{CompatibilityProfile, IwadProfile};
use redlink_engine::{
    DoomPlayerNumber, LineAction, PlayerBody, RuntimeLevel, SkillLevel,
    changing_floor_surfaces, compatibility_for_map, movable_sectors,
};
use redlink_render::mesh::{
    MapScene, SceneError, SceneMaterialKind, TextureRules, build_map_scene,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use web_time::Instant;

use redlink_resources::{
    ColormapSet, DecodedMap, FlatCatalog, IndexedImage, LumpName, MountId,
    Namespace, Palette, PaletteSet, ResourceStore, WallTextureCatalog,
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
    on_status: &mut dyn FnMut(&'static str),
) -> Result<Option<Startup>, AppError> {
    if request.iwad.is_none() {
        return Ok(None);
    }
    on_status("Mounting resources");
    let (resources, iwad_profile) = mount_request_resources(request)?;
    if request.starts_at_title() {
        if let Some(artwork) =
            doom::load(&resources, iwad_profile.mission, None)
        {
            on_composition(artwork);
        }
        on_status("Preparing the title screen");
        let title = load_title(Arc::new(resources), iwad_profile)?;
        phases.mark("assets", Instant::now());
        return Ok(Some(Startup::Title(Box::new(title))));
    }
    on_status("Selecting map");
    let map_name = select_map_name(&resources, &request.warp)?;
    if resources.find_map(map_name).is_some()
        && let Some(artwork) =
            doom::load(&resources, iwad_profile.mission, Some(map_name))
    {
        on_composition(artwork);
    }
    let resources = Arc::new(resources);
    load_mounted_startup_scene(
        &resources,
        iwad_profile,
        map_name,
        StartupGameOptions {
            skill: request.skill,
            no_monsters: request.no_monsters,
            campaign_state: None,
        },
        phases,
        on_status,
    )
    .map(|startup| {
        startup.map(|scene| {
            Startup::Level(Box::new(scene.with_resources(resources)))
        })
    })
}

/// Decodes what the title screen and menus show, without a map.
#[cfg(not(target_arch = "wasm32"))]
fn load_title(
    resources: Arc<ResourceStore>,
    iwad_profile: IwadProfile,
) -> Result<TitleStartup, AppError> {
    let (palettes, palette) = decode_palettes(&resources)?;
    let colormaps = decode_colormaps(&resources)?;
    let pictures = screen::DecodedPictures::load(
        &resources,
        &screen_picture_names(&resources, iwad_profile)?,
        &palette,
    );
    Ok(TitleStartup {
        episodes: available_episodes(&resources),
        colormap: lit_palette(&palette, &colormaps),
        view_palettes: view_palettes(&palettes, &colormaps),
        palette,
        pictures,
        resources,
        iwad_profile,
    })
}

/// Builds the shared CPU scene and prints its geometry-integrity report
/// without preparing player or presentation assets.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn inspect_map_geometry(
    request: &LaunchRequest,
    phases: &mut StartupPhases,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    let map_name = select_map_name(&resources, &request.warp)?;
    let inputs = prepare_scene_inputs(
        &resources,
        map_name,
        request.skill,
        false,
        phases,
        &mut |_| {},
    )?;
    phases.mark("level", Instant::now());
    let scene = build_cpu_scene(&resources, &inputs, phases)?;
    report_scene(&scene);
    Ok(())
}

/// Runs the selected map's actors headlessly and prints their report.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn inspect_actor_sim(
    request: &LaunchRequest,
    tics: u32,
    phases: &mut StartupPhases,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    let map_name = select_map_name(&resources, &request.warp)?;
    let mut inputs = prepare_scene_inputs(
        &resources,
        map_name,
        request.skill,
        request.no_monsters,
        phases,
        &mut |_| {},
    )?;
    super::actor_sim::write_actor_sim_report(
        &mut inputs.level,
        map_name.as_str(),
        tics,
        std::io::stdout().lock(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn mount_request_resources(
    request: &LaunchRequest,
) -> Result<(ResourceStore, IwadProfile), AppError> {
    let iwad = request.iwad.as_deref().ok_or(AppError::MissingIwad)?;
    let mut resources = ResourceStore::new();
    let base = resources.mount_wad_path(iwad)?;
    require_iwad_adapter(&resources, base)?;
    let iwad_profile =
        resources.iwad_profile(base).ok_or(AppError::MountedIwadUnavailable)?;
    if iwad_profile.shareware && !request.files.is_empty() {
        return Err(AppError::SharewareFiles);
    }
    for file in &request.files {
        resources.mount_wad_path(file)?;
    }
    Ok((resources, iwad_profile))
}

#[cfg(target_arch = "wasm32")]
pub(super) fn load_startup_scene_from_bytes(
    bytes: Vec<u8>,
    phases: &mut StartupPhases,
) -> Result<(StartupScene, Arc<ResourceStore>), AppError> {
    let mut resources = ResourceStore::new();
    let base = resources.mount_wad_bytes("selected IWAD", bytes)?;
    require_iwad_adapter(&resources, base)?;
    let iwad_profile =
        resources.iwad_profile(base).ok_or(AppError::MountedIwadUnavailable)?;
    let map_name = select_map_name(&resources, &[])?;
    let startup = load_mounted_startup_scene(
        &resources,
        iwad_profile,
        map_name,
        StartupGameOptions {
            skill: None,
            no_monsters: false,
            campaign_state: None,
        },
        phases,
        &mut |_| {},
    )?
    .ok_or(AppError::MissingStartupScene)?;
    let resources = Arc::new(resources);
    let startup = startup.with_resources(Arc::clone(&resources));
    Ok((startup, resources))
}

#[cfg(target_arch = "wasm32")]
pub(super) fn load_new_game_from_resources(
    resources: &Arc<ResourceStore>,
    episode: Option<u8>,
    skill: SkillLevel,
    phases: &mut StartupPhases,
) -> Result<StartupScene, AppError> {
    let warp = new_game_warp(episode);
    let profile =
        resources.base_iwad_profile().ok_or(AppError::MissingStartupScene)?;
    let map_name = select_map_name(resources, &warp)?;
    load_mounted_startup_scene(
        resources,
        profile,
        map_name,
        StartupGameOptions {
            skill: Some(skill.number()),
            no_monsters: false,
            campaign_state: None,
        },
        phases,
        &mut |_| {},
    )?
    .map(|scene| scene.with_resources(Arc::clone(resources)))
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

struct StartupGameOptions {
    skill: Option<u8>,
    no_monsters: bool,
    campaign_state: Option<(redlink_engine::PlayerInventory, [[bool; 2]; 3])>,
}

fn load_mounted_startup_scene(
    resources: &ResourceStore,
    iwad_profile: IwadProfile,
    map_name: LumpName,
    options: StartupGameOptions,
    phases: &mut StartupPhases,
    on_status: &mut dyn FnMut(&'static str),
) -> Result<Option<StartupScene>, AppError> {
    phases.mark("mount", Instant::now());
    let inputs = prepare_scene_inputs(
        resources,
        map_name,
        options.skill,
        options.no_monsters,
        phases,
        on_status,
    )?;
    let player = match options.campaign_state {
        Some((inventory, keys)) => {
            PlayerBody::spawn_with_campaign_state_for_player(
                &inputs.level,
                inventory,
                keys,
                DoomPlayerNumber::One,
            )
        }
        None => {
            PlayerBody::spawn_for_player(&inputs.level, DoomPlayerNumber::One)
        }
    }
    .map_err(AppError::PlayerSpawn)?;
    on_status("Building map scene");
    phases.mark("level", Instant::now());
    let scene = build_cpu_scene(resources, &inputs, phases)?;
    report_scene(&scene);
    on_status("Preparing game assets");
    let episodes = available_episodes(resources);
    let SceneInputs { palette, palettes, textures, flats, level, .. } = inputs;
    let colormaps = decode_colormaps(resources)?;
    let materials = scene
        .materials
        .iter()
        .map(|material| {
            match material.kind {
                SceneMaterialKind::Wall
                | SceneMaterialKind::MaskedWall
                | SceneMaterialKind::Sky => textures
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
        colormap: lit_palette(&palette, &colormaps),
        view_palettes: view_palettes(&palettes, &colormaps),
    };
    let mut picture_names = screen_picture_names(resources, iwad_profile)?;
    picture_names.extend(crate::map_progression::picture_names(
        resources,
        iwad_profile.id,
        iwad_profile.map_naming_scheme,
        map_name,
    ));
    let pictures =
        screen::DecodedPictures::load(resources, &picture_names, &palette);
    let world_things =
        crate::things::WorldThingSprites::decode(resources, &level, &palette);
    phases.mark("assets", Instant::now());
    Ok(Some(StartupScene {
        scene,
        assets,
        level,
        player,
        episodes,
        palette,
        pictures,
        world_things,
        resources: None,
        map_name,
        iwad_profile,
    }))
}

/// Pictures every screen may show: the font, the status bar, the weapon,
/// the automap marks, the menus and the title pages.
fn screen_picture_names(
    resources: &ResourceStore,
    iwad_profile: IwadProfile,
) -> Result<Vec<LumpName>, AppError> {
    let mut names = MARK_DIGITS
        .iter()
        .chain(iwad_profile.title_pages.iter().map(|page| &page.picture))
        .map(|name| LumpName::parse(name))
        .collect::<Result<Vec<_>, _>>()?;
    names.extend(screen::font_glyph_names(resources));
    names.extend(crate::hud::picture_names(resources));
    names.extend(crate::weapon_sprite::picture_names(resources));
    names.extend(crate::menu::picture_names(iwad_profile));
    Ok(names)
}

fn decode_palettes(
    resources: &ResourceStore,
) -> Result<(PaletteSet, Palette), AppError> {
    let palette_id = resources
        .find(Namespace::Global, LumpName::parse("PLAYPAL")?)
        .ok_or(AppError::MissingStartupResource("PLAYPAL"))?;
    let palettes = resources.decode_palette_set(palette_id)?;
    let palette =
        palettes.palettes().first().ok_or(AppError::EmptyPaletteSet)?.clone();
    Ok((palettes, palette))
}

fn decode_colormaps(
    resources: &ResourceStore,
) -> Result<ColormapSet, AppError> {
    let colormap_id = resources
        .find(Namespace::Global, LumpName::parse("COLORMAP")?)
        .ok_or(AppError::MissingStartupResource("COLORMAP"))?;
    Ok(resources.decode_colormaps(colormap_id)?)
}

fn view_palettes(
    palettes: &PaletteSet,
    colormaps: &ColormapSet,
) -> Vec<ViewPalette> {
    palettes
        .palettes()
        .iter()
        .map(|palette| ViewPalette {
            plain: plain_palette(palette),
            lit: lit_palette(palette, colormaps),
        })
        .collect()
}

pub(super) fn load_campaign_scene(
    resources: Arc<ResourceStore>,
    map_name: LumpName,
    skill: redlink_engine::SkillLevel,
    player_state: Option<(redlink_engine::PlayerInventory, [[bool; 2]; 3])>,
    no_monsters: bool,
    phases: &mut StartupPhases,
    on_status: &mut dyn FnMut(&'static str),
) -> Result<StartupScene, AppError> {
    let profile = resources
        .base_iwad_profile()
        .ok_or_else(|| AppError::MissingMap(map_name.as_str().to_owned()))?;
    load_mounted_startup_scene(
        &resources,
        profile,
        map_name,
        StartupGameOptions {
            skill: Some(skill.number()),
            no_monsters,
            campaign_state: player_state,
        },
        phases,
        on_status,
    )?
    .map(|scene| scene.with_resources(resources))
    .ok_or_else(|| AppError::MissingMap(map_name.as_str().to_owned()))
}

/// Resource and runtime inputs shared by startup and geometry inspection.
struct SceneInputs {
    map: Arc<DecodedMap>,
    profile: CompatibilityProfile,
    palette: Palette,
    palettes: PaletteSet,
    textures: WallTextureCatalog,
    flats: FlatCatalog,
    level: RuntimeLevel,
}

fn prepare_scene_inputs(
    resources: &ResourceStore,
    map_name: LumpName,
    skill: Option<u8>,
    no_monsters: bool,
    phases: &mut StartupPhases,
    on_status: &mut dyn FnMut(&'static str),
) -> Result<SceneInputs, AppError> {
    let marker = resources
        .find_map(map_name)
        .ok_or_else(|| AppError::MissingMap(map_name.as_str().to_owned()))?;
    on_status("Parsing map");
    let map = Arc::new(resources.decode_map(marker)?);
    phases.mark("map", Instant::now());
    // Compatibility selection (complevel and per-map metadata) is future
    // work. Until then, use vanilla Doom 1.9 action rules for classic maps.
    // Map-size limits are not part of this compatibility profile.
    let profile = compatibility_for_map(CompatibilityProfile::DEFAULT, &map);
    let (palettes, palette) = decode_palettes(resources)?;
    on_status("Decoding map textures");
    let textures = resources.decode_wall_textures_for_map(&map, &palette)?;
    let flats = resources.decode_flats()?;
    phases.mark("textures", Instant::now());
    on_status("Building runtime level");
    let mut level =
        RuntimeLevel::from_decoded(Arc::clone(&map), profile, &textures)?;
    level.set_monsters_enabled(!no_monsters);
    if let Some(iwad) = resources.base_iwad_profile() {
        level.set_missing_weapons(iwad.missing_weapons);
    }
    level.start_new_game(SkillLevel::from_number(skill.unwrap_or(3)));
    Ok(SceneInputs { map, profile, palette, palettes, textures, flats, level })
}

fn build_cpu_scene(
    resources: &ResourceStore,
    inputs: &SceneInputs,
    phases: &mut StartupPhases,
) -> Result<MapScene, AppError> {
    let mut scrolling_sides = BTreeMap::<usize, u32>::new();
    for (index, decoded) in inputs.map.linedefs().enumerate() {
        let line = inputs.level.line(index).ok_or_else(|| {
            AppError::MissingRuntimeLine {
                map: inputs.map.name().to_owned(),
                line: index,
            }
        })?;
        if let (Some(side), LineAction::ScrollWall { texels_per_tic }) =
            (decoded.front, line.special.action)
        {
            let rate = scrolling_sides.entry(side).or_default();
            *rate = rate.saturating_add(u32::from(texels_per_tic));
        }
    }
    let scene = build_map_scene(
        &inputs.map,
        &inputs.textures,
        &inputs.flats,
        &movable_sectors(&inputs.level),
        &texture_rules(resources, inputs.profile)?,
        &scrolling_sides,
        &changing_floor_surfaces(&inputs.level),
    )?;
    phases.mark("scene", Instant::now());
    Ok(scene)
}

fn report_scene(scene: &MapScene) {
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
    /// Every PLAYPAL palette, for the red, gold and green view palettes.
    pub(super) view_palettes: Vec<ViewPalette>,
}

/// One PLAYPAL palette's colours, plain and under every colormap row.
pub(super) struct ViewPalette {
    pub(super) plain: Vec<u8>,
    pub(super) lit: Vec<u8>,
}

/// A palette's 256 colours as RGBA8.
pub(super) fn plain_palette(palette: &Palette) -> Vec<u8> {
    (0..=u8::MAX)
        .flat_map(|index| {
            let [red, green, blue] = palette.color(index);
            [red, green, blue, 255]
        })
        .collect()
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
    /// Virtual-screen pictures, uploaded once the renderer exists.
    pub(super) pictures: screen::DecodedPictures,
    /// Static Doom props and pickups decoded from map Things.
    pub(super) world_things: crate::things::WorldThingSprites,
    pub(super) resources: Option<Arc<ResourceStore>>,
    pub(super) map_name: LumpName,
    pub(super) iwad_profile: IwadProfile,
}

/// What startup prepares: a map to play, or the title screen.
pub(super) enum Startup {
    Level(Box<StartupScene>),
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Title(Box<TitleStartup>),
}

/// The resources and pictures the title screen and menus need.
pub(super) struct TitleStartup {
    pub(super) resources: Arc<ResourceStore>,
    pub(super) iwad_profile: IwadProfile,
    pub(super) episodes: Vec<u8>,
    pub(super) palette: Palette,
    /// Row-major RGBA8 lit palette, as in [`SceneAssets::colormap`].
    pub(super) colormap: Vec<u8>,
    pub(super) view_palettes: Vec<ViewPalette>,
    pub(super) pictures: screen::DecodedPictures,
}

impl StartupScene {
    fn with_resources(mut self, resources: Arc<ResourceStore>) -> Self {
        self.resources = Some(resources);
        self
    }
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

/// The warp arguments of a new game's first map in `episode`.
pub(super) fn new_game_warp(episode: Option<u8>) -> Vec<String> {
    episode.map_or_else(
        || vec!["1".to_owned()],
        |episode| vec![episode.to_string(), "1".to_owned()],
    )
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
