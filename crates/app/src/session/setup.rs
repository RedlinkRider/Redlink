use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::Arc;

use redlink_definitions::MapNamingScheme;
use redlink_engine::{SectorMovers, SimulationRate};
use redlink_input::CameraInput;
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
use crate::frame_stats::StartupPhases;
use crate::frame_value::FrameValue;
use crate::hud::HudArt;
use crate::menu::MenuController;
use crate::scene_upload::upload_scene;
use crate::screen::ScreenPictures;
use crate::startup::{SceneAssets, StartupScene};
use crate::things::WorldThingSprites;
use crate::ui::{ScreenUi, ScreenUiId};

pub(super) fn new(
    startup: Option<StartupScene>,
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
    no_monsters: bool,
    resources: Option<Arc<ResourceStore>>,
    map_name: Option<LumpName>,
    edition: Option<&'static str>,
    map_naming_scheme: Option<MapNamingScheme>,
    ui: SessionUiSetup,
}

impl SessionSetup {
    fn new(
        startup: Option<StartupScene>,
        noclip: bool,
        aspect: f64,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let Some(startup) = startup else {
            return Ok(Self::empty());
        };
        Self::from_startup(startup, noclip, aspect, renderer)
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
            no_monsters: false,
            resources: None,
            map_name: None,
            edition: None,
            map_naming_scheme: None,
            ui: SessionUiSetup::default(),
        }
    }

    fn from_startup(
        startup: StartupScene,
        noclip: bool,
        aspect: f64,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let no_monsters = !startup.level.monsters_enabled();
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
        let ui = SessionUiSetup::new(
            &startup.pictures,
            &startup.palette,
            episodes,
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
            AutomapController::new(level, body, aspect, startup.palette, digits)
        });

        Ok(Self {
            scene: Some(startup.scene),
            assets: Some(startup.assets),
            runtime: Some(runtime),
            world_things: Some(startup.world_things),
            automap,
            plane_heights,
            sector_lights,
            no_monsters,
            resources,
            map_name: Some(map_name),
            edition: Some(edition),
            map_naming_scheme: Some(map_naming_scheme),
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
        upload_scene(
            renderer,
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
            no_monsters,
            resources,
            map_name,
            edition,
            map_naming_scheme,
            ui,
            ..
        } = self;
        let SessionUiSetup {
            screen_text,
            menu,
            version_text,
            fps_text,
            loading_message_text,
            game_message_text,
            noclip_text,
            hud_art,
            view_size_text,
            screen_pictures,
        } = ui;
        let batch_materials = scene
            .iter()
            .flat_map(|scene| scene.batches.iter().map(|batch| batch.material))
            .collect();
        Session {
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
            noclip_text,
            hud_art,
            status_face: Default::default(),
            view_size_text,
            resources,
            map_name,
            edition,
            map_naming_scheme,
            no_monsters,
            state: SessionState::Playing,
            pending_campaign: None,
            cheat_input: Default::default(),
            screen_pictures,
            intermission_scale: [1.0, 1.0],
            scene,
            runtime,
            world_things,
            pickup_flash_remaining: 0.0,
            view_forward: None,
            observed_pickup_revision: 0,
            automap,
        }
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
    hud_art: Option<HudArt>,
    view_size_text: Option<ScreenUiId>,
    screen_pictures: Option<ScreenPictures>,
}

impl SessionUiSetup {
    fn new(
        decoded: &crate::screen::DecodedPictures,
        palette: &redlink_resources::Palette,
        episodes: Vec<u8>,
        aspect: f64,
        noclip_active: bool,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let pictures = decoded.upload(renderer, palette)?;
        renderer.set_screen_border_fill(pictures.border_fill())?;
        let hud_art = Some(HudArt::new(&pictures));
        let mut menu = MenuController::new(&pictures, episodes);
        menu.set_viewport_width((aspect * 240.0) as f32);
        let mut screen_text = ScreenUi::new(pictures.font());
        let version_text = Some(screen_text.add_right_aligned(
            concat!("REDLINK V", env!("CARGO_PKG_VERSION")),
            [0.0, 0.0],
        ));
        let noclip_id = screen_text.add_right_aligned("NOCLIP", [0.0, 8.0]);
        screen_text.set_visible(noclip_id, noclip_active);
        let screen_width = (aspect * 240.0) as f32;
        let fps_text =
            Some(screen_text.add_right_aligned("FPS: 0", [screen_width, 2.0]));
        let view_size_text = Some(screen_text.add_right_aligned(
            &format!("HUD SIZE: {}", renderer.screen_blocks()),
            [screen_width, 24.0],
        ));
        let loading_id = screen_text.add_centered("", [0.0, 0.0]);
        screen_text.set_visible(loading_id, false);
        let game_message_text = (0..GAME_MESSAGE_CAPACITY)
            .map(|_| {
                let id = screen_text.add("", GAME_MESSAGE_POSITION);
                screen_text.set_visible(id, false);
                id
            })
            .collect();
        Ok(Self {
            screen_text: Some(screen_text),
            menu: Some(menu),
            version_text,
            fps_text,
            loading_message_text: Some(loading_id),
            game_message_text,
            noclip_text: Some(noclip_id),
            hud_art,
            view_size_text,
            screen_pictures: Some(pictures),
        })
    }
}
