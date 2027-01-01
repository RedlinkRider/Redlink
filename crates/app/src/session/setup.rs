//! Builds a session from a loaded map or the title screen.

use redlink_render::{SceneAssets, ViewPalette};
use std::io::{self, Write};
use std::sync::Arc;

use redlink_definitions::{GameDefinitions, MapNamingScheme};
use redlink_input::{CameraInput, HeldMovement};
use redlink_render::mesh::{MapScene, WaterView};
use redlink_render::{Renderer, ScreenSprite};
use redlink_resources::{LumpName, ResourceStore};
use web_time::Instant;

use crate::presentation_sounds::PresentationSounds;

use super::messages::GameMessages;
use super::overlay_text::OverlayText;
use super::status_bars::StatusBars;
use super::{LevelSong, LineSongs, Progress, Session, SessionState};
use crate::AppError;
use crate::automap::{AutomapController, MARK_DIGITS};
use crate::controls::RuntimeController;
use crate::frame_value::FrameValue;
use crate::menu::{MenuController, MenuGame};
use crate::screen::{ScreenArt, ScreenPictures};
use crate::startup::{Startup, StartupScene, TitleStartup};
use crate::timing::StartupPhases;
use crate::ui::{ScreenUi, ScreenUiId};
use redlink_scene::{
    SectorColormaps, SkyFires, WaterColormaps, WorldThingSprites,
};
use redlink_ui::HudArt;

pub(super) fn new(
    startup: Option<Startup>,
    noclip: bool,
    measure_frames: bool,
    aspect: f64,
    phases: &mut StartupPhases,
    renderer: &mut Renderer<'_>,
) -> Result<Session, AppError> {
    let mut setup = SessionSetup::new(startup, noclip, aspect, renderer)?;
    setup.upload(measure_frames, phases, renderer)?;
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
    water_colormaps: WaterColormaps,
    sector_colormaps: SectorColormaps,
    sky_fires: SkyFires,
    title: bool,
    progress: Progress,
    song: Option<LevelSong>,
    line_songs: LineSongs,
    ui: SessionUiSetup,
}

#[cfg(test)]
mod tests;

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
            MenuGame {
                definitions: title.resources.game_definitions(),
                episodes: title.episodes,
                scheme,
            },
            aspect,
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
            water_colormaps: WaterColormaps::default(),
            sector_colormaps: SectorColormaps::default(),
            sky_fires: SkyFires::default(),
            title: false,
            progress: Progress::default(),
            song: None,
            line_songs: LineSongs::default(),
            ui: SessionUiSetup::default(),
        }
    }

    fn from_startup(
        mut startup: StartupScene,
        noclip: bool,
        aspect: f64,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let level_options = startup.world.level().options();
        let resources = startup.resources.clone();
        let definitions = startup.world.level().definitions();
        let map_name = startup.map_name;
        let edition = startup.iwad_profile.id;
        let map_naming_scheme = startup.iwad_profile.map_naming_scheme;
        let episodes = startup.episodes;

        let mut sector_lights = startup
            .world
            .level()
            .sectors()
            .map(|sector| sector.light_level)
            .collect();
        let mut runtime = RuntimeController::new(startup.world, noclip)?;
        runtime.follow_map_entry(definitions.map_entry(map_name.as_str()));
        runtime.restore_view_pitch(startup.saved.view_pitch);
        let mut plane_heights = Vec::new();
        runtime.plane_heights(&mut plane_heights);
        startup.scene.add_deep_water(
            WaterView::default(),
            &mut plane_heights,
            &mut sector_lights,
        );
        let art = ScreenArt {
            pictures: startup.pictures,
            palette: startup.palette,
            lit_palette: startup.assets.colormap.clone(),
        };
        let mut ui = SessionUiSetup::new(
            art,
            MenuGame { definitions, episodes, scheme: map_naming_scheme },
            aspect,
            renderer,
        )?;
        ui.status_bars = (|| {
            let resources = resources.as_deref()?;
            let pictures = ui.screen_pictures.as_ref()?;
            let palette = &ui.screen_art.as_ref()?.palette;
            StatusBars::new(resources, pictures, map_name, |table| {
                table.map_or_else(
                    || Some(resources.default_translucency(palette)),
                    |table| resources.translucency(table, palette),
                )
            })
        })();
        let digits = MARK_DIGITS.map(|name| {
            LumpName::parse(name)
                .ok()
                .and_then(|name| ui.screen_pictures.as_ref()?.get(name))
        });
        let mut automap = runtime.player().and_then(|(level, body)| {
            AutomapController::new(level, body, aspect, digits)
        });
        if let Some(automap) = &mut automap {
            automap.restore_mapped(&startup.saved.mapped_lines);
        }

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
            water_colormaps: startup.water_colormaps,
            sector_colormaps: startup.sector_colormaps,
            sky_fires: startup.sky_fires,
            title: false,
            progress: startup.saved.progress,
            song: startup.saved.song,
            line_songs: startup.line_songs,
            ui,
        })
    }

    fn upload(
        &mut self,
        measure_frames: bool,
        phases: &mut StartupPhases,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let Some((scene, assets)) =
            self.scene.as_ref().zip(self.assets.as_ref())
        else {
            return Ok(());
        };
        // Before the scene: if the sprites do not fit, the session on screen
        // goes on with a scene that is still its own.
        if let Some(world_things) = &mut self.world_things {
            world_things.upload(renderer, assets)?;
        }
        renderer.upload_map_scene(
            scene,
            assets,
            &self.plane_heights,
            &self.sector_lights,
        )?;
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
            let outcome = runtime.update(
                CameraInput::default(),
                HeldMovement::default(),
                false,
                false,
                0.0,
                true,
            );
            renderer.set_camera(
                outcome.camera.position.to_array(),
                outcome.camera.forward.to_array(),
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
            water_colormaps,
            sector_colormaps,
            sky_fires,
            title,
            progress,
            song,
            line_songs,
            ..
        } = self;
        let SessionUiSetup {
            mut screen_text,
            menu,
            loading_message_text,
            message_rows,
            position_text,
            mut overlay_text,
            hud_art,
            status_bars,
            screen_pictures,
            screen_art,
        } = ui;
        if let (Some(text), Some(overlay_text), Some(title)) = (
            &mut screen_text,
            &mut overlay_text,
            resources
                .as_ref()
                .zip(map_name)
                .and_then(|(resources, map)| resources.map_title(map.as_str())),
        ) {
            overlay_text.set_title(text, &title);
        }
        let batch_materials = scene
            .iter()
            .flat_map(|scene| scene.batches.iter().map(|batch| batch.material))
            .collect();
        let definitions = resources
            .as_ref()
            .map_or_else(GameDefinitions::builtin, |it| it.game_definitions());
        let mut session = Session {
            plane_heights: FrameValue::new(plane_heights),
            sector_lights: FrameValue::new(sector_lights),
            water_view: WaterView::default(),
            texture_scrolls: FrameValue::new(Vec::new()),
            batch_materials: FrameValue::new(batch_materials),
            screen_sprites: FrameValue::new(Vec::<ScreenSprite>::new()),
            screen_text,
            menu,
            loading_message_text,
            presentation_sounds: PresentationSounds::default(),
            messages: GameMessages::new(definitions, message_rows),
            accessibility: crate::accessibility::Accessibility::default(),
            dev: crate::settings::DevSettings::default(),
            screen_covered: false,
            position_text,
            overlay_text,
            hud_art,
            status_bars,
            status_face: Default::default(),
            resources,
            map_name,
            edition,
            map_naming_scheme,
            song,
            line_songs,
            level_options,
            state: SessionState::Playing,
            pending_campaign: None,
            level_restarted: false,
            pending_exit: None,
            cheat_input: Default::default(),
            screen_pictures,
            screen_art,
            progress,
            scene,
            runtime,
            world_things,
            view_palettes,
            water_colormaps,
            sector_colormaps,
            sky_fires,
            water_colormap: None,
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
    loading_message_text: Option<[ScreenUiId; 2]>,
    message_rows: Vec<ScreenUiId>,
    position_text: Option<ScreenUiId>,
    overlay_text: Option<OverlayText>,
    hud_art: Option<HudArt>,
    status_bars: Option<StatusBars>,
    screen_pictures: Option<ScreenPictures>,
    screen_art: Option<ScreenArt>,
}

impl SessionUiSetup {
    fn new(
        art: ScreenArt,
        game: MenuGame,
        aspect: f64,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let pictures = art.upload(renderer)?;
        renderer.set_screen_border_fill(pictures.border_fill())?;
        let hud_art = Some(HudArt::new(&pictures));
        let screen_width = (aspect * 240.0) as f32;
        let mut menu = MenuController::new(
            game.definitions,
            &pictures,
            game.episodes,
            game.scheme,
            screen_width,
        );
        menu.show_hud_size(renderer.screen_blocks());
        menu.show_gamma(renderer.gamma());
        menu.set_viewport_width((aspect * 240.0) as f32);
        let mut screen_text = ScreenUi::new(pictures.font());
        let overlay_text = OverlayText::new(&mut screen_text, &pictures.font());
        let loading_ids = std::array::from_fn(|_| {
            let id = screen_text.add_centered("", [0.0, 0.0]);
            screen_text.set_visible(id, false);
            id
        });
        let message_rows = GameMessages::add_rows(&mut screen_text);
        let position_id = screen_text.add("", [0.0, 0.0]);
        screen_text.set_visible(position_id, false);
        Ok(Self {
            screen_text: Some(screen_text),
            menu: Some(menu),
            loading_message_text: Some(loading_ids),
            message_rows,
            position_text: Some(position_id),
            overlay_text: Some(overlay_text),
            hud_art,
            status_bars: None,
            screen_pictures: Some(pictures),
            screen_art: Some(art),
        })
    }
}
