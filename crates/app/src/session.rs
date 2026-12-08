//! The running map as the renderer sees it: the scene, the simulation or
//! noclip camera driving it, the automap, and the renderer inputs they
//! change from frame to frame.

mod intermission;
mod intermission_ui;

use glam::Vec3;
use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::Arc;
use web_time::Instant;

use redlink_definitions::{GameMessage, MapNamingScheme};
use redlink_engine::{
    CheatInput, PlayerInventory, SectorMovers, SimulationRate, SkillLevel,
};
use redlink_input::{CameraInput, InputState};
use redlink_render::mesh::MapScene;
use redlink_render::{
    Renderer, ScreenFlash, ScreenSprite, screen_position, screen_space_size,
};
use redlink_resources::{LumpName, ResourceStore};

use intermission::SessionState;

use crate::AppError;
use crate::automap::{AutomapController, MARK_DIGITS};
use crate::controls::{Camera, RuntimeController};
use crate::frame_stats::StartupPhases;
use crate::frame_value::FrameValue;
use crate::hud::HudArt;
use crate::menu::{MenuAction, MenuController, MenuKind};
use crate::scene_upload::upload_scene;
use crate::screen::ScreenPictures;
use crate::startup::StartupScene;
use crate::things::{ThingFrame, WorldThingSprites};
use crate::ui::{ScreenUi, ScreenUiId};

const PICKUP_FLASH_DURATION: f32 = 6.0 / 35.0;
const PICKUP_FLASH_STRENGTH: f32 = 0.06;
const GAME_MESSAGE_CAPACITY: usize = 4;
const GAME_MESSAGE_DURATION_SECONDS: f32 = 4.0;
const GAME_MESSAGE_POSITION: [f32; 2] = [0.0, 0.0];
const GAME_MESSAGE_LINE_SPACING: f32 = 10.0;
pub(super) struct Session {
    scene: Option<MapScene>,
    runtime: Option<RuntimeController>,
    world_things: Option<WorldThingSprites>,
    pickup_flash_remaining: f32,
    /// Direction the world was last drawn facing, for `--frame-stats`.
    view_forward: Option<Vec3>,
    observed_pickup_revision: u64,
    pub(super) automap: Option<AutomapController>,
    plane_heights: FrameValue<f32>,
    sector_lights: FrameValue<i32>,
    batch_materials: FrameValue<usize>,
    /// Virtual-screen pictures placed this frame.
    screen_sprites: FrameValue<ScreenSprite>,
    /// Live text overlays using the mounted IWAD's font.
    screen_text: Option<ScreenUi>,
    /// Doom-font main menu, drawn after the world and automap.
    menu: Option<MenuController>,
    version_text: Option<ScreenUiId>,
    fps_text: Option<ScreenUiId>,
    loading_message_text: Option<ScreenUiId>,
    game_message_text: Vec<ScreenUiId>,
    game_messages: VecDeque<(GameMessage, f32)>,
    fps_visible: bool,
    noclip_text: Option<ScreenUiId>,
    hud_art: Option<HudArt>,
    view_size_text: Option<ScreenUiId>,
    resources: Option<Arc<ResourceStore>>,
    map_name: Option<LumpName>,
    edition: Option<&'static str>,
    map_naming_scheme: Option<MapNamingScheme>,
    no_monsters: bool,
    state: SessionState,
    pending_campaign: Option<CampaignTransition>,
    cheat_input: CheatInput,
    screen_pictures: Option<ScreenPictures>,
    intermission_scale: [f32; 2],
}

pub(super) struct CampaignTransition {
    pub(super) resources: Arc<ResourceStore>,
    pub(super) map: LumpName,
    pub(super) skill: SkillLevel,
    pub(super) player_state: Option<(PlayerInventory, [[bool; 2]; 3])>,
    pub(super) no_monsters: bool,
    pub(super) show_loading_message: bool,
}

impl Session {
    /// Uploads the initial scene and prepares its runtime and frame data.
    pub(super) fn new(
        startup: Option<StartupScene>,
        noclip: bool,
        measure_frames: bool,
        aspect: f64,
        phases: &mut StartupPhases,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        let mut plane_heights = Vec::new();
        let mut sector_lights = Vec::new();
        let mut screen_text = None;
        let mut menu = None;
        let mut version_text = None;
        let mut fps_text = None;
        let mut loading_message_text = None;
        let mut game_message_text = Vec::new();
        let mut noclip_text = None;
        let mut hud_art = None;
        let mut view_size_text = None;
        let mut resources = None;
        let mut map_name = None;
        let mut edition = None;
        let mut map_naming_scheme = None;
        let mut no_monsters = false;
        let mut screen_pictures = None;
        let (scene, assets, mut world_things, mut runtime, automap) =
            match startup {
                Some(startup) => {
                    no_monsters = !startup.level.monsters_enabled();
                    resources = startup.resources.clone();
                    map_name = Some(startup.map_name);
                    edition = Some(startup.iwad_profile.id);
                    map_naming_scheme =
                        Some(startup.iwad_profile.map_naming_scheme);
                    let episodes = startup.episodes.clone();
                    sector_lights.extend(
                        startup
                            .level
                            .sectors()
                            .map(|sector| sector.light_level),
                    );
                    SectorMovers::new(&startup.level, SimulationRate::DEFAULT)
                        .interpolated_plane_heights(
                            &startup.level,
                            &mut plane_heights,
                        );
                    let runtime = RuntimeController::new(
                        startup.level,
                        startup.player,
                        noclip,
                    )?;
                    let pictures =
                        startup.pictures.upload(renderer, &startup.palette)?;
                    screen_pictures = Some(pictures.clone());
                    renderer.set_screen_border_fill(pictures.border_fill())?;
                    hud_art = Some(HudArt::new(&pictures));
                    let mut controller =
                        MenuController::new(&pictures, episodes);
                    controller.set_viewport_width((aspect * 240.0) as f32);
                    menu = Some(controller);
                    let mut text = ScreenUi::new(pictures.font());
                    version_text = Some(text.add_right_aligned(
                        concat!("REDLINK V", env!("CARGO_PKG_VERSION")),
                        [0.0, 0.0],
                    ));
                    let noclip_id =
                        text.add_right_aligned("NOCLIP", [0.0, 8.0]);
                    text.set_visible(noclip_id, runtime.noclip_active());
                    noclip_text = Some(noclip_id);
                    let screen_width = (aspect * 240.0) as f32;
                    fps_text = Some(
                        text.add_right_aligned("FPS: 0", [screen_width, 2.0]),
                    );
                    view_size_text = Some(text.add_right_aligned(
                        &format!("HUD SIZE: {}", renderer.screen_blocks()),
                        [screen_width, 24.0],
                    ));
                    let loading_id = text.add_centered("", [0.0, 0.0]);
                    text.set_visible(loading_id, false);
                    loading_message_text = Some(loading_id);
                    for _ in 0..GAME_MESSAGE_CAPACITY {
                        let message_id = text.add("", GAME_MESSAGE_POSITION);
                        text.set_visible(message_id, false);
                        game_message_text.push(message_id);
                    }
                    screen_text = Some(text);
                    let digits = MARK_DIGITS.map(|name| {
                        LumpName::parse(name)
                            .ok()
                            .and_then(|name| pictures.get(name))
                    });
                    let automap = runtime.player().and_then(|(level, body)| {
                        AutomapController::new(
                            level,
                            body,
                            aspect,
                            startup.palette,
                            digits,
                        )
                    });
                    (
                        Some(startup.scene),
                        Some(startup.assets),
                        Some(startup.world_things),
                        Some(runtime),
                        automap,
                    )
                }
                None => (None, None, None, None, None),
            };
        if let (Some(scene), Some(assets)) = (scene.as_ref(), assets.as_ref()) {
            upload_scene(
                renderer,
                scene,
                assets,
                &plane_heights,
                &sector_lights,
            )?;
            if let Some(world_things) = &mut world_things {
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
            // Visible surfaces map automap lines; only a simulated player has
            // an automap.
            renderer.set_surface_visibility(automap.is_some());
            if let Some(runtime) = runtime.as_mut() {
                let (camera, _, _, _) =
                    runtime.update(CameraInput::default(), false, 0.0, !noclip);
                renderer.set_camera(
                    camera.position.to_array(),
                    camera.forward.to_array(),
                    runtime.level_tics(),
                )?;
            }
        }
        Ok(Self {
            plane_heights: FrameValue::new(plane_heights),
            sector_lights: FrameValue::new(sector_lights),
            batch_materials: FrameValue::new(
                scene
                    .iter()
                    .flat_map(|scene| {
                        scene.batches.iter().map(|batch| batch.material)
                    })
                    .collect(),
            ),
            screen_sprites: FrameValue::new(Vec::new()),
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
            view_size_text,
            resources,
            map_name,
            edition,
            map_naming_scheme,
            no_monsters,
            state: SessionState::Playing,
            pending_campaign: None,
            cheat_input: CheatInput::default(),
            screen_pictures,
            intermission_scale: [1.0, 1.0],
            scene,
            runtime,
            world_things,
            pickup_flash_remaining: 0.0,
            view_forward: None,
            observed_pickup_revision: 0,
            automap,
        })
    }

    pub(super) fn has_scene(&self) -> bool {
        self.scene.is_some()
    }

    pub(super) fn menu_kind(&self) -> Option<MenuKind> {
        self.menu.as_ref().and_then(MenuController::active)
    }

    /// Direction the world was last drawn facing.
    pub(super) const fn view_forward(&self) -> Option<Vec3> {
        self.view_forward
    }

    pub(super) fn menu_open(&self) -> bool {
        self.menu_kind().is_some()
    }

    pub(super) fn intermission_active(&self) -> bool {
        matches!(&self.state, SessionState::Intermission(_))
    }

    pub(super) fn take_campaign_transition(
        &mut self,
    ) -> Option<CampaignTransition> {
        self.pending_campaign.take()
    }

    pub(super) fn cheat_character(&mut self, character: char) {
        if !matches!(self.state, SessionState::Playing) {
            return;
        }
        let Some(action) = self.cheat_input.push(character) else {
            return;
        };
        let (Some(resources), Some(naming_scheme), Some(runtime)) =
            (&self.resources, self.map_naming_scheme, &self.runtime)
        else {
            return;
        };
        let Some(map) = crate::map_progression::cheat_destination(
            resources,
            naming_scheme,
            action,
        ) else {
            tracing::debug!(?action, "cheat map is not available");
            return;
        };
        let (skill, _, _, _) = runtime.campaign_state();
        self.pending_campaign = Some(CampaignTransition {
            resources: Arc::clone(resources),
            map,
            skill,
            player_state: None,
            no_monsters: self.no_monsters,
            show_loading_message: true,
        });
    }

    pub(super) fn show_map_loading_message(&mut self, map: LumpName) {
        let Some((text, id)) =
            self.screen_text.as_mut().zip(self.loading_message_text)
        else {
            return;
        };
        let title = self
            .resources
            .as_ref()
            .and_then(|resources| resources.map_title(map.as_str()));
        let message = title.map_or_else(
            || format!("Loading {}...", map.as_str()),
            |title| format!("Loading {}: {title}...", map.as_str()),
        );
        text.set_text(id, &message);
        text.set_visible(id, true);
    }

    pub(super) fn clear_map_loading_message(&mut self) {
        if let (Some(text), Some(id)) =
            (&mut self.screen_text, self.loading_message_text)
        {
            text.set_visible(id, false);
        }
    }

    pub(super) fn open_menu(&mut self, kind: MenuKind) {
        if let Some(menu) = &mut self.menu {
            menu.open(kind);
        }
    }

    pub(super) fn close_menu(&mut self) {
        if let Some(menu) = &mut self.menu {
            menu.close();
        }
    }

    pub(super) fn menu_key(
        &mut self,
        key: winit::keyboard::KeyCode,
    ) -> Option<MenuAction> {
        self.menu.as_mut().and_then(|menu| menu.key(key))
    }

    pub(super) fn menu_cursor_moved(&mut self, point: [f32; 2]) {
        if let Some(menu) = &mut self.menu {
            menu.cursor_moved(point);
        }
    }

    pub(super) fn menu_click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        self.menu.as_mut().and_then(|menu| menu.click(point))
    }

    pub(super) fn toggle_noclip(&mut self) {
        if let Some(runtime) = &mut self.runtime {
            runtime.toggle_noclip();
            if let (Some(text), Some(id)) =
                (&mut self.screen_text, self.noclip_text)
            {
                text.set_visible(id, runtime.noclip_active());
            }
        }
    }

    pub(super) fn toggle_fps(&mut self) {
        self.fps_visible = !self.fps_visible;
        if let (Some(text), Some(id)) = (&mut self.screen_text, self.fps_text) {
            text.set_visible(id, self.fps_visible);
        }
    }

    pub(super) fn change_view_size(
        &mut self,
        renderer: &mut Renderer<'_>,
        direction: i16,
    ) {
        let blocks = (i16::from(renderer.screen_blocks()) + direction)
            .clamp(2, 12) as u8;
        renderer.set_screen_blocks(blocks);
        if let (Some(text), Some(id)) =
            (&mut self.screen_text, self.view_size_text)
        {
            text.set_text(id, &format!("HUD SIZE: {blocks}"));
        }
    }

    /// Updates the right-aligned FPS overlay without changing its anchor.
    pub(super) fn set_fps(&mut self, fps: u32) {
        if let (Some(text), Some(id)) = (&mut self.screen_text, self.fps_text) {
            let label = format!("FPS: {fps}");
            text.set_text(id, &label);
        }
    }

    /// Advances the runtime by `elapsed` seconds of `input` and uploads
    /// what changed: the camera, plane heights, the automap, map-thing spawn
    /// pictures, animated and switched materials, sector lights and overlays.
    pub(super) fn update(
        &mut self,
        input: &mut InputState,
        elapsed: f32,
        simulate_gameplay: bool,
        window_size: (u32, u32),
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let [screen_width, screen_height] =
            screen_space_size(window_size.0, window_size.1);
        self.intermission_scale = [screen_width / 320.0, screen_height / 200.0];
        if self.intermission_active() {
            // Intermission art owns the whole screen; the gameplay view-size
            // border flat must not tile around the reduced 3D viewport.
            renderer.set_screen_border_fill(None)?;
        }
        if input.take_noclip_toggle()
            && let Some(runtime) = &mut self.runtime
        {
            runtime.toggle_noclip();
            if let (Some(text), Some(id)) =
                (&mut self.screen_text, self.noclip_text)
            {
                text.set_visible(id, runtime.noclip_active());
            }
        }
        // HUD state is sampled before simulation. World and pickup feedback
        // use the state produced by this update.
        self.prepare_screen_overlays(window_size, renderer.screen_blocks());
        let was_intermission = self.intermission_active();
        let camera = self.advance_runtime(input, elapsed, simulate_gameplay);
        if !was_intermission && self.intermission_active() {
            self.release_current_map(renderer)?;
        }
        if let Some(camera) = camera {
            self.sync_world_frame(camera, window_size, elapsed, renderer)?;
        }
        self.finish_screen_frame(elapsed, window_size, renderer)
    }

    fn release_current_map(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        self.scene = None;
        self.runtime = None;
        self.world_things = None;
        self.automap = None;
        self.plane_heights.clear();
        self.sector_lights.clear();
        self.batch_materials.clear();
        self.screen_sprites.clear();
        self.screen_text = None;
        self.game_message_text.clear();
        self.game_messages.clear();
        self.menu = None;
        self.hud_art = None;
        self.pickup_flash_remaining = 0.0;
        renderer.clear_scene();
        renderer.set_surface_visibility(false);
        renderer.set_screen_border_fill(None)?;
        Ok(())
    }

    fn prepare_screen_overlays(
        &mut self,
        window_size: (u32, u32),
        screen_blocks: u8,
    ) {
        let top_right = screen_position(
            [window_size.0 as f32, 0.0],
            window_size.0,
            window_size.1,
        );
        let player_hud = self.runtime.as_ref().and_then(|runtime| {
            runtime.player().map(|(_, player)| (player.inventory(), *player))
        });
        let intermission = self.intermission_active();
        let screen_sprites = self.screen_sprites.next();
        if !intermission
            && let (Some(hud), Some((inventory, player))) =
                (&self.hud_art, player_hud)
        {
            match screen_blocks {
                2..=10 => {
                    hud.append(
                        screen_sprites,
                        top_right[0],
                        inventory,
                        &player,
                    );
                }
                11 => hud.append_mini(
                    screen_sprites,
                    top_right[0],
                    inventory,
                    &player,
                ),
                _ => {}
            }
        }
        if !intermission && let Some(text) = &mut self.screen_text {
            if let Some(id) = self.version_text {
                text.set_position(id, [top_right[0], top_right[1] + 8.0]);
            }
            if let Some(id) = self.noclip_text {
                text.set_position(id, [top_right[0], top_right[1] + 16.0]);
            }
            if let Some(id) = self.fps_text {
                text.set_position(id, top_right);
            }
            if let Some(id) = self.view_size_text {
                text.set_position(id, [top_right[0], top_right[1] + 24.0]);
            }
            if let Some(id) = self.loading_message_text {
                let center = screen_space_size(window_size.0, window_size.1);
                text.set_position(id, [center[0] * 0.5, center[1] * 0.5]);
            }
            for (index, id) in self.game_message_text.iter().enumerate() {
                if let Some((message, _)) = self.game_messages.get(index) {
                    text.set_text(*id, message.text());
                    text.set_position(
                        *id,
                        [
                            GAME_MESSAGE_POSITION[0],
                            GAME_MESSAGE_POSITION[1]
                                + index as f32 * GAME_MESSAGE_LINE_SPACING,
                        ],
                    );
                    text.set_visible(*id, true);
                } else {
                    text.set_visible(*id, false);
                }
            }
            text.append_sprites(screen_sprites);
        }
    }

    fn advance_runtime(
        &mut self,
        input: &mut InputState,
        elapsed: f32,
        simulate_gameplay: bool,
    ) -> Option<Camera> {
        if self.intermission_active() {
            let button = input.take_use_request() | input.take_attack_request();
            self.advance_intermission(button, elapsed);
            input.take_camera_input();
            return None;
        }
        let runtime = self.runtime.as_mut()?;
        let use_requested = input.take_use_request();
        let _ = input.take_attack_request();
        let camera_input = input.take_camera_input();
        let (camera, restarted, exit_request, message) = runtime.update(
            camera_input,
            use_requested,
            elapsed,
            simulate_gameplay,
        );
        for message in message {
            if GAME_MESSAGE_CAPACITY > 0 {
                if self.game_messages.len() == GAME_MESSAGE_CAPACITY {
                    self.game_messages.pop_front();
                }
                self.game_messages
                    .push_back((message, GAME_MESSAGE_DURATION_SECONDS));
            }
        }
        if restarted && let Some((level, body)) = runtime.player() {
            *input = InputState::default();
            self.pickup_flash_remaining = 0.0;
            self.observed_pickup_revision = level.thing_pickup_revision();
            if let Some(automap) = &mut self.automap {
                automap.reset_for_new_game(level, body);
            }
        }
        let noclip_active = runtime.noclip_active();
        if let Some(exit) = exit_request {
            self.start_campaign(exit);
            if self.intermission_active() {
                return None;
            }
        }
        if let (Some(text), Some(id)) =
            (&mut self.screen_text, self.noclip_text)
        {
            text.set_visible(id, noclip_active);
        }
        Some(camera)
    }

    fn sync_world_frame(
        &mut self,
        camera: Camera,
        window_size: (u32, u32),
        elapsed: f32,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let Some(runtime) = self.runtime.as_ref() else { return Ok(()) };
        renderer.set_camera(
            camera.position.to_array(),
            camera.forward.to_array(),
            runtime.level_tics(),
        )?;
        self.view_forward = Some(camera.forward);
        if let Some((level, _)) = runtime.player() {
            let revision = level.thing_pickup_revision();
            if revision != self.observed_pickup_revision {
                self.observed_pickup_revision = revision;
                self.pickup_flash_remaining = PICKUP_FLASH_DURATION;
            }
        }
        let view_tangents = renderer.scene_view_tangents();
        runtime.plane_heights(self.plane_heights.next());
        let plane_heights = self.plane_heights.next().as_slice();
        if let (Some(world_things), Some((level, _))) =
            (&mut self.world_things, runtime.player())
        {
            world_things.sync(
                level,
                runtime.level_tics(),
                ThingFrame {
                    camera_position: camera.position.to_array(),
                    camera_forward: camera.forward.to_array(),
                    view_tangents,
                    plane_heights,
                },
                renderer,
            )?;
        }
        if let Some(heights) = self.plane_heights.changed_nonempty() {
            renderer.set_plane_heights(heights)?;
            if let Some(automap) = &mut self.automap {
                automap.mark_dirty();
            }
        }
        if let (Some(automap), Some((level, body))) =
            (&mut self.automap, runtime.player())
        {
            automap.update(
                level,
                body,
                window_size,
                f64::from(elapsed),
                renderer,
                self.screen_sprites.next(),
            )?;
        }
        if let Some(scene) = &self.scene {
            scene.batch_materials(
                runtime.level_seconds(),
                |line| runtime.switch_toggled(line),
                |sector| {
                    let (level, _) = runtime.player()?;
                    level.floor_flat(sector)
                },
                self.batch_materials.next(),
            );
            if let Some(materials) = self.batch_materials.changed() {
                renderer.set_batch_materials(materials)?;
            }
        }
        runtime.sector_lights(self.sector_lights.next());
        if let Some(lights) = self.sector_lights.changed_nonempty() {
            renderer.set_sector_lights(lights)?;
        }
        Ok(())
    }

    fn finish_screen_frame(
        &mut self,
        elapsed: f32,
        window_size: (u32, u32),
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let flash_strength = if self.pickup_flash_remaining > 0.0 {
            PICKUP_FLASH_STRENGTH
                * (self.pickup_flash_remaining / PICKUP_FLASH_DURATION)
                    .clamp(0.0, 1.0)
        } else {
            0.0
        };
        renderer.set_screen_flash(if self.intermission_active() {
            ScreenFlash::default()
        } else {
            ScreenFlash { color: [1.0, 0.84, 0.56], strength: flash_strength }
        })?;
        let elapsed = if elapsed.is_finite() { elapsed.max(0.0) } else { 0.0 };
        self.pickup_flash_remaining =
            (self.pickup_flash_remaining - elapsed).max(0.0);
        for (_, remaining) in &mut self.game_messages {
            *remaining = (*remaining - elapsed).max(0.0);
        }
        self.game_messages.retain(|(_, remaining)| *remaining > 0.0);

        if let Some(menu) = &mut self.menu {
            let viewport_width =
                screen_space_size(window_size.0, window_size.1)[0];
            menu.set_viewport_width(viewport_width);
            menu.advance(elapsed, self.screen_sprites.next());
        }
        if let SessionState::Intermission(intermission) = &mut self.state {
            intermission.ui.set_scale(self.intermission_scale);
            intermission.ui.append_sprites(self.screen_sprites.next());
        }

        if let Some(sprites) = self.screen_sprites.changed() {
            renderer.set_screen_sprites(sprites)?;
        }
        Ok(())
    }
}
