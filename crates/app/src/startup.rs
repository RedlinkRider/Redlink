//! Loading the startup map: resources, scene, level and player.

use redlink_definitions::{GameDefinitions, IwadProfile};
#[cfg(target_arch = "wasm32")]
use redlink_engine::SkillLevel;
use redlink_engine::{
    DoomPlayerNumber, LevelOptions, PlayerBody, RuntimeLevel, World,
};
use redlink_render::mesh::MapScene;
use std::sync::Arc;

use redlink_render::{SceneAssets, ViewPalette, lit_palette};
use redlink_scene::{
    SectorColormaps, SkyFires, WaterColormaps, WorldThingSprites,
    build_level_mesh, decode_level_assets,
};
use web_time::Instant;

use redlink_resources::{
    DecodedMap, FlatCatalog, LoadedMap, LumpName, Palette, PaletteSet,
    ResourceStore, WallTextureCatalog,
};
use redlink_ui::StatusBarPictures;
use tracing::warn;

use crate::automap::MARK_DIGITS;
#[cfg(not(target_arch = "wasm32"))]
use crate::cli::LaunchRequest;
#[cfg(not(target_arch = "wasm32"))]
use crate::loading::{LoadingComposition, doom};
#[cfg(not(target_arch = "wasm32"))]
use crate::saved_game::{MapMatch, SavedGame};
use crate::session::{CampaignTransition, LineSongs, SavedPlay, SavedSession};
use crate::timing::StartupPhases;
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
    if let Some(path) = &request.load_game {
        let game = SavedGame::read(path)?;
        let map = game.map.name;
        if let Some(artwork) =
            doom::load(&resources, iwad_profile.mission, Some(map))
        {
            on_composition(artwork);
        }
        if game.map.compare(&resources) != MapMatch::Same {
            let wads: Vec<_> =
                game.map.wads.iter().map(|wad| &wad.file_name).collect();
            warn!(%map, ?wads, "the game was saved with other WADs");
        }
        let resources = Arc::new(resources);
        let transition =
            CampaignTransition::to_saved(resources, map, game.play);
        let scene = load_campaign_scene(transition, phases, on_status)?;
        return Ok(Some(Startup::Level(Box::new(scene))));
    }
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
            level: request.level_options(),
            ..StartupGameOptions::default()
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
    let (palettes, palette) = resources.decode_game_palettes()?;
    let colormaps = resources.decode_game_colormaps()?;
    let pictures = screen::DecodedPictures::load(
        &resources,
        &screen_picture_names(
            resources.game_definitions(),
            &resources,
            iwad_profile,
        )?,
        &palette,
    );
    Ok(TitleStartup {
        episodes: available_episodes(&resources),
        colormap: lit_palette(&palette, &colormaps),
        view_palettes: ViewPalette::all(&palettes, &colormaps),
        palette,
        pictures,
        resources,
        iwad_profile,
    })
}

/// Writes the selected map's geometry-integrity report.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
pub(super) fn inspect_map_geometry(
    request: &LaunchRequest,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    let map_name = select_map_name(&resources, &request.warp)?;
    redlink_devtools::write_map_geometry_report(
        &resources,
        map_name,
        LevelOptions { no_monsters: false, ..request.level_options() },
        std::io::stdout().lock(),
    )?;
    Ok(())
}

/// Accounts for the floors and ceilings of the selected map, or of every map
/// without `-warp`.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
pub(super) fn audit_map_geometry(
    request: &LaunchRequest,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    redlink_devtools::write_geometry_audit(
        &resources,
        &selected_maps(request, &resources)?,
        request.level_options(),
        std::io::stdout().lock(),
    )?;
    Ok(())
}

/// Runs the selected map's actors headlessly and prints their report.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
pub(super) fn inspect_actor_sim(
    request: &LaunchRequest,
    run: &redlink_devtools::ActorSimRun,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    let map_name = select_map_name(&resources, &request.warp)?;
    redlink_devtools::write_actor_sim_report(
        &resources,
        map_name,
        request.level_options(),
        run,
        std::io::stdout().lock(),
    )?;
    Ok(())
}

/// Runs the selected map and player headlessly and prints their report.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
pub(super) fn inspect_world_sim(
    request: &LaunchRequest,
    run: &redlink_devtools::WorldSimRun,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    let map_name = select_map_name(&resources, &request.warp)?;
    redlink_devtools::write_world_sim_report(
        &resources,
        map_name,
        request.level_options(),
        run,
        std::io::stdout().lock(),
    )?;
    Ok(())
}

/// The map `-warp` selects, or every map without it.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
fn selected_maps(
    request: &LaunchRequest,
    resources: &ResourceStore,
) -> Result<Vec<LumpName>, AppError> {
    if request.warp.is_empty() {
        Ok(resources.map_names())
    } else {
        Ok(vec![select_map_name(resources, &request.warp)?])
    }
}

/// Lists the line specials of the selected map, or of every map without
/// `-warp`.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
pub(super) fn inspect_specials(
    request: &LaunchRequest,
    numbers: &[i32],
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    redlink_devtools::write_specials_report(
        &resources,
        &selected_maps(request, &resources)?,
        request.level_options(),
        numbers,
        std::io::stdout().lock(),
    )?;
    Ok(())
}

/// Reports the view coverage of the selected map, or of every map without
/// `-warp`.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
pub(super) fn inspect_view_coverage(
    request: &LaunchRequest,
    run: &redlink_devtools::ViewCoverageRun,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    let maps = selected_maps(request, &resources)?;
    redlink_devtools::write_view_coverage_report(
        &resources,
        &maps,
        request.level_options(),
        run,
        std::io::stdout().lock(),
    )?;
    Ok(())
}

/// Draws one view of the selected map to the PNG file `output`.
#[cfg(all(feature = "devtools", not(target_arch = "wasm32")))]
pub(super) fn write_snapshot(
    request: &LaunchRequest,
    view: &redlink_devtools::SnapshotView,
    output: &std::path::Path,
    against: Option<&std::path::Path>,
) -> Result<(), AppError> {
    let (resources, _) = mount_request_resources(request)?;
    let map_name = select_map_name(&resources, &request.warp)?;
    let screenshot = redlink_devtools::render_snapshot(
        &resources,
        map_name,
        request.level_options(),
        view,
    )?;
    let comparison = if let Some(baseline) = against {
        let file = std::fs::File::open(baseline).map_err(|error| {
            AppError::Platform {
                operation: "open the baseline snapshot",
                message: error.to_string(),
            }
        })?;
        Some(redlink_devtools::compare_png(
            &screenshot,
            std::io::BufReader::new(file),
        ))
    } else {
        None
    };
    let file = if against.is_some() {
        std::fs::File::create_new(output)
    } else {
        std::fs::File::create(output)
    }
    .map_err(|error| AppError::Platform {
        operation: "create the snapshot file",
        message: error.to_string(),
    })?;
    redlink_devtools::write_png(&screenshot, std::io::BufWriter::new(file))?;
    if let Some(comparison) = comparison {
        comparison?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn mount_request_resources(
    request: &LaunchRequest,
) -> Result<(ResourceStore, IwadProfile), AppError> {
    let iwad = request.iwad.as_deref().ok_or(AppError::MissingIwad)?;
    let (mut resources, profile) =
        ResourceStore::mount_game(iwad, &request.files)?;
    for patch in &request.deh {
        resources.mount_patch_path(patch)?;
    }
    Ok((resources, profile))
}

#[cfg(any(target_arch = "wasm32", test))]
pub(super) fn load_startup_scene_from_bytes(
    bytes: Vec<u8>,
    phases: &mut StartupPhases,
) -> Result<(StartupScene, Arc<ResourceStore>), AppError> {
    let mut resources = ResourceStore::new();
    let base = resources.mount_wad_bytes("selected IWAD", bytes)?;
    let iwad_profile = resources.require_iwad_profile(base)?;
    let map_name = select_map_name(&resources, &[])?;
    let startup = load_mounted_startup_scene(
        &resources,
        iwad_profile,
        map_name,
        StartupGameOptions::default(),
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
    map: LumpName,
    skill: SkillLevel,
    phases: &mut StartupPhases,
) -> Result<StartupScene, AppError> {
    let profile =
        resources.base_iwad_profile().ok_or(AppError::MissingStartupScene)?;
    load_mounted_startup_scene(
        resources,
        profile,
        map,
        StartupGameOptions {
            level: LevelOptions { skill, ..LevelOptions::default() },
            ..StartupGameOptions::default()
        },
        phases,
        &mut |_| {},
    )?
    .map(|scene| scene.with_resources(Arc::clone(resources)))
    .ok_or(AppError::MissingStartupScene)
}

#[derive(Default)]
struct StartupGameOptions {
    level: LevelOptions,
    inventory: Option<redlink_engine::PlayerInventory>,
    saved: Option<SavedPlay>,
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
        options.level,
        phases,
        on_status,
    )?;
    let player = match options.inventory {
        Some(inventory) => PlayerBody::spawn_with_inventory_for_player(
            &inputs.level,
            inventory,
            DoomPlayerNumber::One,
        ),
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
    let SceneInputs { palette, palettes, textures, flats, level, map, .. } =
        inputs;
    let mut assets = decode_level_assets(
        resources, &scene, &textures, &flats, &palette, &palettes,
    )?;
    let sky_fires = SkyFires::light(
        resources.sky_definitions(),
        &scene.materials,
        &mut assets,
    );
    let sector_colormaps = SectorColormaps::decode(
        resources,
        &map,
        &level,
        &palette,
        &palettes,
        &mut assets,
    )?;
    let water_colormaps =
        WaterColormaps::decode(resources, &map, &level, &palette, &palettes)?;
    let line_songs = LineSongs::collect(&map, &level);
    let game = level.definitions();
    let mut picture_names =
        screen_picture_names(game, resources, iwad_profile)?;
    picture_names.extend(crate::map_progression::picture_names(
        game,
        resources,
        iwad_profile.id,
        iwad_profile.map_naming_scheme,
        map_name,
    ));
    let mut pictures =
        screen::DecodedPictures::load(resources, &picture_names, &palette);
    pictures.add_translated(
        resources,
        &crate::map_progression::translated_pictures(
            resources,
            iwad_profile.map_naming_scheme,
            map_name,
        ),
        &palette,
    );
    let bars = StatusBarPictures::new(resources);
    pictures.add_translated(resources, &bars.translated, &palette);
    for flat in bars.flats {
        pictures.prefer_flat(resources, flat, &palette);
    }
    let entry = game.map_entry(map_name.as_str());
    if let Some(name) = entry.and_then(|entry| entry.story_backdrop) {
        pictures.prefer_flat(resources, name, &palette);
    }
    let mut world = Box::new(World::new(level, player));
    let saved = match options.saved {
        Some(play) => {
            world.restore(play.world)?;
            play.session
        }
        None => SavedSession::default(),
    };
    let world_things =
        WorldThingSprites::decode(resources, world.level(), &palette);
    phases.mark("assets", Instant::now());
    Ok(Some(StartupScene {
        scene,
        assets,
        water_colormaps,
        sector_colormaps,
        sky_fires,
        line_songs,
        world,
        saved,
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
    game: &GameDefinitions,
    resources: &ResourceStore,
    iwad_profile: IwadProfile,
) -> Result<Vec<LumpName>, AppError> {
    let mut names = MARK_DIGITS
        .iter()
        .chain(iwad_profile.title_pages.iter().map(|page| &page.picture))
        .map(|name| LumpName::parse(name))
        .collect::<Result<Vec<_>, _>>()?;
    names.extend(resources.demo_loop().iter().map(|page| page.picture));
    names.extend(screen::font_glyph_names(resources));
    names.extend(redlink_ui::hud_picture_names(resources));
    let mut others = StatusBarPictures::new(resources).pictures;
    others.retain(|name| !names.contains(name));
    names.extend(others);
    names.extend(crate::weapon_sprite::picture_names(game, resources));
    names.extend(crate::menu::picture_names(game, iwad_profile));
    Ok(names)
}

pub(super) fn load_campaign_scene(
    transition: CampaignTransition,
    phases: &mut StartupPhases,
    on_status: &mut dyn FnMut(&'static str),
) -> Result<StartupScene, AppError> {
    let CampaignTransition {
        resources,
        map: map_name,
        options,
        inventory,
        saved,
        ..
    } = transition;
    let profile = resources
        .base_iwad_profile()
        .ok_or_else(|| AppError::MissingMap(map_name.as_str().to_owned()))?;
    load_mounted_startup_scene(
        &resources,
        profile,
        map_name,
        StartupGameOptions { level: options, inventory, saved },
        phases,
        on_status,
    )?
    .map(|scene| scene.with_resources(resources))
    .ok_or_else(|| AppError::MissingMap(map_name.as_str().to_owned()))
}

/// Resource and runtime inputs shared by startup and geometry inspection.
struct SceneInputs {
    map: Arc<DecodedMap>,
    palette: Palette,
    palettes: PaletteSet,
    textures: WallTextureCatalog,
    flats: FlatCatalog,
    level: RuntimeLevel,
}

fn prepare_scene_inputs(
    resources: &ResourceStore,
    map_name: LumpName,
    options: LevelOptions,
    phases: &mut StartupPhases,
    on_status: &mut dyn FnMut(&'static str),
) -> Result<SceneInputs, AppError> {
    let (palettes, palette) = resources.decode_game_palettes()?;
    let LoadedMap {
        map,
        data,
        textures,
        compat_level,
        compat_options,
        definitions,
    } = resources.load_map_with_status(map_name, &palette, on_status)?;
    on_status("Building runtime level");
    let profile = RuntimeLevel::start_profile(&data, compat_level)
        .with_options(compat_options);
    let switch_pairs = resources.decode_switch_pairs(profile, &textures)?;
    let level = RuntimeLevel::start(
        &data,
        profile,
        definitions,
        &|name| textures.side_height(name),
        &switch_pairs,
        options,
        resources.base_iwad_profile().as_ref(),
    )?;
    let flats = resources.decode_flats()?;
    phases.mark("level", Instant::now());
    Ok(SceneInputs { map, palette, palettes, textures, flats, level })
}

fn build_cpu_scene(
    resources: &ResourceStore,
    inputs: &SceneInputs,
    phases: &mut StartupPhases,
) -> Result<MapScene, AppError> {
    let scene = build_level_mesh(
        resources,
        &inputs.map,
        &inputs.level,
        &inputs.textures,
        &inputs.flats,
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

pub(super) struct StartupScene {
    pub(super) scene: MapScene,
    pub(super) assets: SceneAssets,
    pub(super) water_colormaps: WaterColormaps,
    pub(super) sector_colormaps: SectorColormaps,
    pub(super) sky_fires: SkyFires,
    pub(super) line_songs: LineSongs,
    pub(super) world: Box<World>,
    /// What the session goes on from; a new level starts with the default.
    pub(super) saved: SavedSession,
    /// Episodic map sets expose their available episode start maps here.
    pub(super) episodes: Vec<u8>,
    pub(super) palette: Palette,
    /// Virtual-screen pictures, uploaded once the renderer exists.
    pub(super) pictures: screen::DecodedPictures,
    /// Static Doom props and pickups decoded from map Things.
    pub(super) world_things: WorldThingSprites,
    pub(super) resources: Option<Arc<ResourceStore>>,
    pub(super) map_name: LumpName,
    pub(super) iwad_profile: IwadProfile,
}

/// What startup prepares: a map to play, or the title screen.
pub(super) enum Startup {
    Level(Box<StartupScene>),
    #[cfg_attr(
        target_arch = "wasm32",
        expect(dead_code, reason = "the browser always starts in a level")
    )]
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
