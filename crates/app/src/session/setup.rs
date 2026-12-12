use redlink_render::{SceneAssets, ViewPalette};
use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::Arc;

use redlink_definitions::MapNamingScheme;
use redlink_engine::{SectorMovers, SimulationRate};
use redlink_input::{CameraInput, HeldMovement};
use redlink_render::mesh::MapScene;
use redlink_render::{Renderer, ScreenSprite};
use redlink_resources::{LumpName, ResourceStore};
use web_time::Instant;

use super::{
    GAME_MESSAGE_CAPACITY, GAME_MESSAGE_POSITION, Session, SessionState,
};
use crate::AppError;
use crate::automap::{AutomapController, MARK_DIGITS};
use crate::controls::RuntimeController;
use crate::frame_value::FrameValue;
use crate::hud::HudArt;
use crate::menu::{MenuController, MenuGame};
use crate::screen::{ScreenArt, ScreenPictures};
use crate::startup::{Startup, StartupScene, TitleStartup};
use crate::things::WorldThingSprites;
use crate::timing::StartupPhases;
use crate::ui::{ScreenUi, ScreenUiId};

/// Where the automap's map title sits, its bottom on the status bar's top.
/// Source: `HU_TITLEX`, `HU_TITLEY`.
const MAP_TITLE_LEFT: f32 = 0.0;
const MAP_TITLE_BOTTOM: f32 = 167.0;

pub(super) fn new(
    startup: Option<Startup>,
    noclip: bool,
    measure_frames: bool,
    aspect: f64,
    phases: &mut StartupPhases,
    renderer: &mut Renderer<'_>,
) -> Result<Session, AppError> {
    let mut setup = SessionSetup::new(startup, noclip, aspect, renderer)?;
    setup.upload(noclip, measure_frames, phases, renderer)?;
    Ok(setup.into_session())
}

struct SessionSetup {
    scene: Option<MapScene>,
    assets: Option<SceneAssets>,
    runtime: Option<RuntimeController>,
    world_things: Option<WorldThingSprites>,
    automap: Option<AutomapController>,
    plane_heights: Vec<f32>,
    sector_lights: Vec<i32>,
    level_options: redlink_engine::LevelOptions,
    resources: Option<Arc<ResourceStore>>,
    map_name: Option<LumpName>,
    edition: Option<&'static str>,
    map_naming_scheme: Option<MapNamingScheme>,
    view_palettes: Vec<ViewPalette>,
    title: bool,
    ui: SessionUiSetup,
}

impl SessionSetup {
    fn new(
        startup: Option<Startup>,
        noclip: bool,
        aspect: f64,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        match startup {
            None => Ok(Self::empty()),
            Some(Startup::Level(startup)) => {
                Self::from_startup(*startup, noclip, aspect, renderer)
            }
            Some(Startup::Title(title)) => {
                Self::from_title(*title, aspect, renderer)
            }
        }
    }

    fn from_title(
        title: TitleStartup,
        aspect: f64,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let scheme = title.iwad_profile.map_naming_scheme;
        let art = ScreenArt {
            pictures: title.pictures,
            palette: title.palette,
            lit_palette: title.colormap,
        };
        let ui = SessionUiSetup::new(
            art,
            MenuGame { episodes: title.episodes, scheme },
            aspect,
            false,
            renderer,
        )?;
        Ok(Self {
            resources: Some(title.resources),
            edition: Some(title.iwad_profile.id),
            map_naming_scheme: Some(scheme),
            view_palettes: title.view_palettes,
            title: true,
            ui,
            ..Self::empty()
        })
    }

    fn empty() -> Self {
        Self {
            scene: None,
            assets: None,
            runtime: None,
            world_things: None,
            automap: None,
            plane_heights: Vec::new(),
            sector_lights: Vec::new(),
            level_options: redlink_engine::LevelOptions::default(),
            resources: None,
            map_name: None,
            edition: None,
            map_naming_scheme: None,
            view_palettes: Vec::new(),
            title: false,
            ui: SessionUiSetup::default(),
        }
    }

    fn from_startup(
        mut startup: StartupScene,
        noclip: bool,
        aspect: f64,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let level_options = startup.level.options();
        let resources = startup.resources.clone();
        let map_name = startup.map_name;
        let edition = startup.iwad_profile.id;
        let map_naming_scheme = startup.iwad_profile.map_naming_scheme;
        let episodes = startup.episodes;

        let sector_lights =
            startup.level.sectors().map(|sector| sector.light_level).collect();
        let mut plane_heights = Vec::new();
        SectorMovers::new(&startup.level, SimulationRate::DEFAULT)
            .interpolated_plane_heights(&startup.level, &mut plane_heights);

        let runtime =
            RuntimeController::new(startup.level, startup.player, noclip)?;
        let art = ScreenArt {
            pictures: startup.pictures,
            palette: startup.palette,
            lit_palette: startup.assets.colormap.clone(),
        };
        let ui = SessionUiSetup::new(
            art,
            MenuGame { episodes, scheme: map_naming_scheme },
            aspect,
            runtime.noclip_active(),
            renderer,
        )?;
        let digits = MARK_DIGITS.map(|name| {
            LumpName::parse(name)
                .ok()
                .and_then(|name| ui.screen_pictures.as_ref()?.get(name))
        });
        let automap = runtime.player().and_then(|(level, body)| {
            AutomapController::new(level, body, aspect, digits)
        });

        let view_palettes = std::mem::take(&mut startup.assets.view_palettes);
        Ok(Self {
            scene: Some(startup.scene),
            assets: Some(startup.assets),
            runtime: Some(runtime),
            world_things: Some(startup.world_things),
            automap,
            plane_heights,
            sector_lights,
            level_options,
            resources,
            map_name: Some(map_name),
            edition: Some(edition),
            map_naming_scheme: Some(map_naming_scheme),
            view_palettes,
            title: false,
            ui,
        })
    }

    fn upload(
        &mut self,
        noclip: bool,
        measure_frames: bool,
        phases: &mut StartupPhases,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let Some((scene, assets)) =
            self.scene.as_ref().zip(self.assets.as_ref())
        else {
            return Ok(());
        };
        renderer.upload_map_scene(
            scene,
            assets,
            &self.plane_heights,
            &self.sector_lights,
        )?;
        if let Some(world_things) = &mut self.world_things {
            world_things.upload(renderer, assets)?;
        }
        phases.mark("upload", Instant::now());
        if measure_frames {
            writeln!(
                io::stdout().lock(),
                "{phases}; scene: {} vertices, {} triangles, {} batches, \
                 {} clusters, {} materials; adapter: {}",
                scene.vertices.len(),
                scene.indices.len() / 3,
                scene.batches.len(),
                scene.clusters.len(),
                scene.materials.len(),
                renderer.adapter(),
            )?;
        }
        renderer.set_surface_visibility(self.automap.is_some());
        if let Some(runtime) = &mut self.runtime {
            let (camera, _, _, _) = runtime.update(
                CameraInput::default(),
                HeldMovement::default(),
                false,
                false,
                0.0,
                !noclip,
            );
            renderer.set_camera(
                camera.position.to_array(),
                camera.forward.to_array(),
                runtime.level_tics(),
            )?;
        }
        Ok(())
    }

    fn into_session(self) -> Session {
        let Self {
            scene,
            runtime,
            world_things,
            automap,
            plane_heights,
            sector_lights,
            level_options,
            resources,
            map_name,
            edition,
            map_naming_scheme,
            ui,
            view_palettes,
            title,
            ..
        } = self;
        let SessionUiSetup {
            mut screen_text,
            menu,
            version_text,
            fps_text,
            loading_message_text,
            game_message_text,
            noclip_text,
            position_text,
            map_title_text,
            hud_art,
            screen_pictures,
            screen_art,
        } = ui;
        if let (Some(text), Some(id), Some(title)) = (
            &mut screen_text,
            map_title_text,
            resources
                .as_ref()
                .zip(map_name)
                .and_then(|(resources, map)| resources.map_title(map.as_str())),
        ) {
            text.set_text(id, &title);
        }
        let batch_materials = scene
            .iter()
            .flat_map(|scene| scene.batches.iter().map(|batch| batch.material))
            .collect();
        let mut session = Session {
            plane_heights: FrameValue::new(plane_heights),
            sector_lights: FrameValue::new(sector_lights),
            batch_materials: FrameValue::new(batch_materials),
            screen_sprites: FrameValue::new(Vec::<ScreenSprite>::new()),
            screen_text,
            menu,
            version_text,
            fps_text,
            loading_message_text,
            game_message_text,
            game_messages: VecDeque::new(),
            fps_visible: true,
            show_messages: true,
            screen_covered: false,
            noclip_text,
            position_text,
            map_title_text,
            hud_art,
            status_face: Default::default(),
            resources,
            map_name,
            edition,
            map_naming_scheme,
            level_options,
            state: SessionState::Playing,
            pending_campaign: None,
            level_restarted: false,
            pending_exit: None,
            cheat_input: Default::default(),
            screen_pictures,
            screen_art,
            did_secret: false,
            scene,
            runtime,
            world_things,
            view_palettes,
            // A previous session may leave a tinted palette behind.
            applied_palette: None,
            #[cfg(feature = "devtools")]
            view_forward: None,
            #[cfg(feature = "devtools")]
            phase_times: super::PhaseTimes::default(),
            automap,
        };
        if title {
            session.start_title();
        }
        session
    }
}

#[derive(Default)]
struct SessionUiSetup {
    screen_text: Option<ScreenUi>,
    menu: Option<MenuController>,
    version_text: Option<ScreenUiId>,
    fps_text: Option<ScreenUiId>,
    loading_message_text: Option<ScreenUiId>,
    game_message_text: Vec<ScreenUiId>,
    noclip_text: Option<ScreenUiId>,
    position_text: Option<ScreenUiId>,
    map_title_text: Option<ScreenUiId>,
    hud_art: Option<HudArt>,
    screen_pictures: Option<ScreenPictures>,
    screen_art: Option<ScreenArt>,
}

impl SessionUiSetup {
    fn new(
        art: ScreenArt,
        game: MenuGame,
        aspect: f64,
        noclip_active: bool,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let pictures = art.upload(renderer)?;
        renderer.set_screen_border_fill(pictures.border_fill())?;
        let hud_art = Some(HudArt::new(&pictures));
        let screen_width = (aspect * 240.0) as f32;
        let mut menu = MenuController::new(
            &pictures,
            game.episodes,
            game.scheme,
            screen_width,
        );
        menu.show_hud_size(renderer.screen_blocks());
        menu.show_gamma(renderer.gamma());
        menu.set_viewport_width((aspect * 240.0) as f32);
        let mut screen_text = ScreenUi::new(pictures.font());
        let version_text =
            Some(screen_text.add_right_aligned("DEBUG: F12", [0.0, 0.0]));
        let noclip_id = screen_text.add_right_aligned("NOCLIP", [0.0, 8.0]);
        screen_text.set_visible(noclip_id, noclip_active);
        let fps_text =
            Some(screen_text.add_right_aligned("FPS: 0", [screen_width, 2.0]));
        let font_height = f32::from(pictures.font().line_height());
        let map_title_id = screen_text
            .add("", [MAP_TITLE_LEFT, MAP_TITLE_BOTTOM - font_height]);
        screen_text.set_visible(map_title_id, false);
        let loading_id = screen_text.add_centered("", [0.0, 0.0]);
        screen_text.set_visible(loading_id, false);
        let game_message_text = (0..GAME_MESSAGE_CAPACITY)
            .map(|_| {
                let id = screen_text.add("", GAME_MESSAGE_POSITION);
                screen_text.set_visible(id, false);
                id
            })
            .collect();
        let position_id = screen_text.add("", GAME_MESSAGE_POSITION);
        screen_text.set_visible(position_id, false);
        Ok(Self {
            screen_text: Some(screen_text),
            menu: Some(menu),
            version_text,
            fps_text,
            loading_message_text: Some(loading_id),
            game_message_text,
            noclip_text: Some(noclip_id),
            position_text: Some(position_id),
            map_title_text: Some(map_title_id),
            hud_art,
            screen_pictures: Some(pictures),
            screen_art: Some(art),
        })
    }
}
