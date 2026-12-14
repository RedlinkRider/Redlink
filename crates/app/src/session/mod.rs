//! The running map as the renderer sees it: the scene, the simulation or
//! noclip camera driving it, the automap, and the renderer inputs they
//! change from frame to frame.

mod intermission;
mod intermission_ui;
mod overlay_text;
mod setup;
mod title;

#[cfg(feature = "devtools")]
use glam::Vec3;
use std::collections::VecDeque;
use std::sync::Arc;

use redlink_definitions::{GameMessage, MapNamingScheme};
use redlink_engine::{
    CheatAction, CheatInput, LevelOptions, PlayerInventory, PlayerWeapon,
    SkillLevel,
};
use redlink_input::InputState;
use redlink_render::mesh::MapScene;
use redlink_render::{
    Renderer, ScreenFlash, ScreenSprite, ViewLight, screen_position,
    screen_space_size,
};
use redlink_resources::{LumpName, ResourceStore};

use intermission::SessionState;
use overlay_text::OverlayText;

/// CPU time spent running game tics and building world sprites.
#[cfg(feature = "devtools")]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PhaseTimes {
    pub(crate) simulation: std::time::Duration,
    pub(crate) sprites: std::time::Duration,
}

use crate::AppError;
use crate::accessibility::Accessibility;
use crate::automap::AutomapController;
use crate::controls::{Camera, RuntimeController};
use crate::frame_value::FrameValue;
use crate::hud::face::{FaceInput, StatusFace};
use crate::hud::{HudArt, SCREEN_HEIGHT, STATUS_BAR_TOP};
use crate::menu::{
    MenuAction, MenuController, MenuKind, MenuShortcut, next_gamma,
};
use crate::screen::ScreenPictures;
use crate::settings::{DevSettings, RedlinkSettings, Settings};
use crate::things::{ThingFrame, WorldThingSprites};
use crate::ui::{ScreenUi, ScreenUiId};
use crate::weapon_sprite::WeaponLight;
use redlink_render::ViewPalette;

const GAME_MESSAGE_CAPACITY: usize = 4;
const GAME_MESSAGE_DURATION_SECONDS: f32 = 4.0;
const GAME_MESSAGE_POSITION: [f32; 2] = [0.0, 0.0];
const GAME_MESSAGE_LINE_SPACING: f32 = 10.0;
pub(super) struct Session {
    scene: Option<MapScene>,
    runtime: Option<RuntimeController>,
    world_things: Option<WorldThingSprites>,
    /// Every PLAYPAL palette, plain and lit.
    view_palettes: Vec<ViewPalette>,
    /// The PLAYPAL palette the renderer draws with; `None` sends it again.
    applied_palette: Option<u8>,
    /// Direction the world was last drawn facing, for frame statistics.
    #[cfg(feature = "devtools")]
    view_forward: Option<Vec3>,
    /// CPU time spent since frame statistics last took it.
    #[cfg(feature = "devtools")]
    phase_times: PhaseTimes,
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
    loading_message_text: Option<ScreenUiId>,
    game_message_text: Vec<ScreenUiId>,
    game_messages: VecDeque<(GameMessage, f32)>,
    /// Whether game messages are shown. Source: `showMessages`.
    show_messages: bool,
    accessibility: Accessibility,
    /// The developer switches in force.
    dev: DevSettings,
    /// Whether a full-screen page blacks out the frame.
    screen_covered: bool,
    /// The free-flight camera's position line, shown while it flies.
    position_text: Option<ScreenUiId>,
    overlay_text: Option<OverlayText>,
    hud_art: Option<HudArt>,
    status_face: StatusFace,
    resources: Option<Arc<ResourceStore>>,
    map_name: Option<LumpName>,
    edition: Option<&'static str>,
    map_naming_scheme: Option<MapNamingScheme>,
    level_options: LevelOptions,
    state: SessionState,
    pending_campaign: Option<CampaignTransition>,
    /// The level restarted for a dead player this frame.
    level_restarted: bool,
    /// An exit taken this frame. The level is drawn once more, with the exit
    /// switch flipped, before the intermission starts. Source: `G_ExitLevel`
    /// leaving `G_DoCompleted` to the next tic.
    pending_exit: Option<redlink_engine::ExitKind>,
    cheat_input: CheatInput,
    screen_pictures: Option<ScreenPictures>,
    /// What `screen_pictures` was uploaded from, to restore after the
    /// loading screen replaces the screen images.
    screen_art: Option<crate::screen::ScreenArt>,
    /// Whether the player took a secret exit since starting the game or
    /// last dying; the episode map splats the secret level then. Source:
    /// `didsecret`.
    did_secret: bool,
}

pub(super) struct CampaignTransition {
    pub(super) resources: Arc<ResourceStore>,
    pub(super) map: LumpName,
    pub(super) options: LevelOptions,
    pub(super) inventory: Option<PlayerInventory>,
    pub(super) show_loading_message: bool,
    /// Whether the player took a secret exit this episode.
    pub(super) did_secret: bool,
}

impl Session {
    /// Builds the initial session state and uploads its renderer data.
    pub(super) fn new(
        startup: Option<crate::startup::Startup>,
        noclip: bool,
        measure_frames: bool,
        aspect: f64,
        phases: &mut crate::timing::StartupPhases,
        renderer: &mut Renderer<'_>,
    ) -> Result<Self, AppError> {
        setup::new(startup, noclip, measure_frames, aspect, phases, renderer)
    }

    /// Uploads the session's screen pictures again, after the loading screen
    /// replaced them.
    pub(super) fn restore_screen_art(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), redlink_render::RenderError> {
        let Some(art) = &self.screen_art else { return Ok(()) };
        let pictures = art.upload(renderer)?;
        renderer.set_screen_border_fill(pictures.border_fill())?;
        self.screen_pictures = Some(pictures);
        Ok(())
    }

    pub(super) fn has_scene(&self) -> bool {
        self.scene.is_some()
    }

    pub(super) fn menu_kind(&self) -> Option<MenuKind> {
        self.menu.as_ref().and_then(MenuController::active)
    }

    /// Direction the world was last drawn facing.
    #[cfg(feature = "devtools")]
    pub(super) const fn view_forward(&self) -> Option<Vec3> {
        self.view_forward
    }

    /// Takes the CPU time spent since the last call.
    #[cfg(feature = "devtools")]
    pub(super) fn take_phase_times(&mut self) -> PhaseTimes {
        std::mem::take(&mut self.phase_times)
    }

    /// The missiles in flight and whether player one lives.
    #[cfg(feature = "devtools")]
    pub(super) fn fight_report(&self) -> Option<(usize, bool)> {
        let (level, body) = self.runtime.as_ref()?.player()?;
        Some((redlink_devtools::missiles_in_flight(level), body.is_alive()))
    }

    /// Turns god mode on for player one when it is off.
    #[cfg(feature = "devtools")]
    pub(super) fn hold_god_mode(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            return;
        };
        if runtime
            .player()
            .is_some_and(|(_, body)| !body.inventory().god_mode())
        {
            runtime.toggle_god_mode();
        }
    }

    /// The loading screen of a new game in `episode`, built from the
    /// mounted resources.
    pub(super) fn new_game_loading_art(
        &self,
        episode: Option<u8>,
    ) -> Option<crate::loading::LoadingComposition> {
        let resources = self.resources.as_deref()?;
        let warp = crate::startup::new_game_warp(episode);
        let map = crate::startup::select_map_name(resources, &warp).ok()?;
        resources.find_map(map)?;
        let mission = crate::map_progression::game_mission(
            resources,
            self.map_naming_scheme?,
        );
        crate::loading::doom::load(resources, mission, Some(map))
    }

    pub(super) fn menu_open(&self) -> bool {
        self.menu_kind().is_some()
    }

    pub(super) fn intermission_active(&self) -> bool {
        matches!(&self.state, SessionState::Intermission(_))
    }

    /// Whether a full-screen page shows instead of the level: the
    /// intermission, the finale or the title screen.
    fn showing_page(&self) -> bool {
        self.intermission_active() || self.title_active()
    }

    /// Whether a level, intermission or finale is showing.
    pub(super) fn in_game(&self) -> bool {
        self.has_scene() || self.intermission_active()
    }

    /// Keeps the secret exit taken on the previous map of the campaign.
    pub(super) fn set_did_secret(&mut self, did_secret: bool) {
        self.did_secret = did_secret;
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
        let player = self.runtime.as_ref().and_then(RuntimeController::player);
        if action.refused_on_nightmare()
            && player.is_some_and(|(level, _)| {
                level.skill() == SkillLevel::Nightmare
                    && level.profile().flags.nightmare_refuses_cheats
            })
        {
            return;
        }
        let position = player.map(|(_, body)| position_message(body));
        let message = match action {
            CheatAction::GodMode => self.runtime.as_mut().map(|runtime| {
                if runtime.toggle_god_mode() {
                    GameMessage::DegreelessnessOn
                } else {
                    GameMessage::DegreelessnessOff
                }
            }),
            CheatAction::AllWeapons | CheatAction::AllWeaponsAndKeys => {
                let keys = action == CheatAction::AllWeaponsAndKeys;
                self.runtime.as_mut().map(|runtime| {
                    runtime.give_all_weapons(keys);
                    if keys {
                        GameMessage::AllWeaponsAndKeys
                    } else {
                        GameMessage::AllWeapons
                    }
                })
            }
            CheatAction::NoClipping => self.runtime.as_mut().map(|runtime| {
                if runtime.toggle_no_clipping() {
                    GameMessage::NoClippingOn
                } else {
                    GameMessage::NoClippingOff
                }
            }),
            CheatAction::Choppers => self.runtime.as_mut().map(|runtime| {
                runtime.give_choppers();
                GameMessage::Choppers
            }),
            CheatAction::Position => position,
            CheatAction::Behold(None) => Some(GameMessage::BeholdPowers),
            CheatAction::Behold(Some(power)) => {
                self.runtime.as_mut().map(|runtime| {
                    runtime.toggle_power(power);
                    GameMessage::PowerToggled
                })
            }
            CheatAction::Music { first, second } => self
                .map_naming_scheme
                .map(|scheme| music_message(scheme, first, second)),
            CheatAction::AutomapReveal => {
                if let Some(automap) = &mut self.automap {
                    automap.cycle_cheat();
                }
                None
            }
            CheatAction::LevelWarp { .. } => None,
        };
        if let Some(message) = message {
            push_game_message(
                &mut self.game_messages,
                message,
                self.show_messages,
            );
        }
        if !matches!(action, CheatAction::LevelWarp { .. }) {
            return;
        }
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
        let (skill, _, _) = runtime.campaign_state();
        self.pending_campaign = Some(CampaignTransition {
            resources: Arc::clone(resources),
            map,
            options: LevelOptions { skill, ..self.level_options },
            inventory: None,
            show_loading_message: true,
            did_secret: false,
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
        let message =
            format!("Loading {}...", title.as_deref().unwrap_or(map.as_str()));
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
        let in_game = self.in_game();
        if let Some(menu) = &mut self.menu {
            menu.set_in_game(in_game);
            menu.open(kind);
        }
    }

    pub(super) fn open_menu_shortcut(&mut self, shortcut: MenuShortcut) {
        let in_game = self.in_game();
        if let Some(menu) = &mut self.menu {
            menu.set_in_game(in_game);
            menu.open_shortcut(shortcut);
        }
    }

    /// Leaves the level, intermission or finale for the title screen, with
    /// a wipe. Source: `M_EndGameResponse`, `D_StartTitle`.
    pub(super) fn end_game(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        renderer.capture_wipe_start();
        if self.has_scene() {
            self.release_current_map(renderer)?;
        }
        self.pending_campaign = None;
        self.start_title();
        Ok(())
    }

    /// Toggles the detail level and says which, as F5 does.
    pub(super) fn toggle_detail(&mut self) {
        if let Some(menu) = &mut self.menu {
            let high = menu.toggle_detail();
            self.announce_detail(high);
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

    pub(super) fn editing_name(&self) -> bool {
        self.menu.as_ref().is_some_and(MenuController::editing_name)
    }

    /// Feeds a key press and its text to the name being typed.
    pub(super) fn name_key(
        &mut self,
        key: Option<winit::keyboard::KeyCode>,
        text: Option<&str>,
    ) -> Option<MenuAction> {
        self.menu.as_mut().and_then(|menu| menu.name_key(key, text))
    }

    pub(super) fn menu_cursor_moved(&mut self, point: [f32; 2]) {
        if let Some(menu) = &mut self.menu {
            menu.cursor_moved(point);
        }
    }

    pub(super) fn menu_scroll(&mut self, forward: bool) {
        if let Some(menu) = &mut self.menu {
            menu.scroll(forward);
        }
    }

    pub(super) fn menu_click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        self.menu.as_mut().and_then(|menu| menu.click(point))
    }

    pub(super) fn toggle_noclip(&mut self) {
        if let Some(runtime) = &mut self.runtime {
            runtime.toggle_noclip();
        }
    }

    /// Shows in the menu whether the camera flies freely and whether `freeze`
    /// stops the world.
    pub(super) fn show_level_switches(&mut self, freeze: bool) {
        let free_flight =
            self.runtime.as_ref().is_some_and(RuntimeController::noclip_active);
        if let Some(menu) = &mut self.menu {
            menu.show_level_switches(free_flight, freeze);
        }
    }

    /// Selects whether arch-viles raise crushed corpses as ghost monsters.
    pub(super) fn set_ghost_monsters(&mut self, enabled: bool) {
        if let Some(runtime) = &mut self.runtime {
            runtime.set_ghost_monsters(enabled);
        }
        if let Some(menu) = &mut self.menu {
            menu.show_ghost_monsters(enabled);
        }
    }

    /// Switches the running level's engine quirks.
    pub(super) fn set_compatibility_flags(
        &mut self,
        flags: redlink_definitions::CompatibilityFlags,
    ) {
        if let Some(runtime) = &mut self.runtime {
            runtime.set_compatibility_flags(flags);
        }
        if let Some(menu) = &mut self.menu {
            menu.show_compatibility(flags);
        }
    }

    /// Reports messages turned on or off; the report shows either way.
    /// Source: `M_ChangeMessages`.
    pub(super) fn announce_messages(&mut self, shown: bool) {
        let message = if shown {
            GameMessage::MessagesOn
        } else {
            GameMessage::MessagesOff
        };
        push_game_message(&mut self.game_messages, message, true);
    }

    /// Applies the player's preferences to the running session.
    pub(super) fn apply_settings(
        &mut self,
        settings: Settings,
        redlink: &RedlinkSettings,
    ) {
        if let Some(overlay) = &mut self.overlay_text {
            overlay
                .show(redlink.shown_text, redlink.dev.active().renderer_info);
        }
        self.show_messages = settings.show_messages;
        self.accessibility = redlink.accessibility;
        self.dev = redlink.dev.active();
        if let Some(runtime) = &mut self.runtime {
            runtime.set_always_run(settings.always_run);
            runtime.set_mouselook(settings.mouselook);
            runtime.set_view_bob(redlink.accessibility.view_bob_scale());
            runtime
                .set_flickering_lights(redlink.accessibility.flickering_lights);
        }
        if let Some(menu) = &mut self.menu {
            menu.show_messages(settings.show_messages);
            menu.show_mouse_sensitivity(settings.mouse_sensitivity);
            menu.show_options_field_of_view(redlink.field_of_view_degrees);
            menu.show_always_run(settings.always_run);
            menu.show_screen_melt(settings.screen_melt);
            menu.show_mouselook(settings.mouselook);
            menu.show_invert_mouse(settings.invert_mouse);
            menu.show_vsync(redlink.vsync);
            menu.show_field_of_view(redlink.field_of_view_degrees);
            menu.show_redlink_settings(redlink);
        }
    }

    /// Shows the view size and gamma level in the menus.
    pub(super) fn show_view_settings(&mut self, screen_blocks: u8, gamma: u8) {
        if let Some(menu) = &mut self.menu {
            menu.show_hud_size(screen_blocks);
            menu.show_gamma(gamma);
        }
    }

    /// Reports the detail level just chosen, which changes nothing else.
    /// Source: `M_ChangeDetail`.
    pub(super) fn announce_detail(&mut self, high: bool) {
        let message =
            if high { GameMessage::DetailHigh } else { GameMessage::DetailLow };
        push_game_message(&mut self.game_messages, message, self.show_messages);
    }

    pub(super) fn change_view_size(
        &mut self,
        renderer: &mut Renderer<'_>,
        direction: i16,
    ) {
        let blocks = (i16::from(renderer.screen_blocks()) + direction)
            .clamp(2, 12) as u8;
        renderer.set_screen_blocks(blocks);
        if let Some(menu) = &mut self.menu {
            menu.show_hud_size(blocks);
        }
    }

    /// Steps the gamma correction level, wrapping at both ends.
    pub(super) fn change_gamma(
        &mut self,
        renderer: &mut Renderer<'_>,
        brighter: bool,
    ) {
        let level = next_gamma(renderer.gamma(), brighter);
        renderer.set_gamma(level);
        self.applied_palette = None;
        if let Some(menu) = &mut self.menu {
            menu.show_gamma(level);
        }
    }

    /// Sends the palette again with the next frame, after the renderer's
    /// colour filter changed.
    pub(super) const fn refresh_palette(&mut self) {
        self.applied_palette = None;
    }

    /// Steps to the next gamma correction level and says which, as F11 does.
    pub(super) fn cycle_gamma(&mut self, renderer: &mut Renderer<'_>) {
        self.change_gamma(renderer, true);
        push_game_message(
            &mut self.game_messages,
            GameMessage::Gamma(renderer.gamma()),
            self.show_messages,
        );
    }

    /// Steps the view size up, wrapping from the largest to the smallest.
    pub(super) fn cycle_view_size(&mut self, renderer: &mut Renderer<'_>) {
        let direction = if renderer.screen_blocks() >= 12 { -10 } else { 1 };
        self.change_view_size(renderer, direction);
    }

    /// Updates the right-aligned FPS overlay without changing its anchor.
    pub(super) fn set_fps(&mut self, fps: u32) {
        if let (Some(text), Some(overlay)) =
            (&mut self.screen_text, &self.overlay_text)
        {
            overlay.set_fps(text, fps);
        }
    }

    #[cfg(feature = "devtools")]
    pub(super) fn set_renderer_info(&mut self, info: &str) {
        if let (Some(text), Some(overlay)) =
            (&mut self.screen_text, &self.overlay_text)
        {
            overlay.set_renderer(text, info);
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
        if self.showing_page() {
            // Page art owns the whole screen; the gameplay view-size border
            // flat must not tile around the reduced 3D viewport.
            renderer.set_screen_border_fill(None)?;
        }
        if input.take_noclip_toggle()
            && let Some(runtime) = &mut self.runtime
        {
            runtime.toggle_noclip();
        }
        // HUD state is sampled before simulation. World and pickup feedback
        // use the state produced by this update.
        self.prepare_screen_overlays(window_size, renderer.screen_blocks());
        let was_intermission = self.intermission_active();
        let screen = self.game_screen();
        #[cfg(feature = "devtools")]
        let started = web_time::Instant::now();
        let camera = self.advance_runtime(input, elapsed, simulate_gameplay);
        #[cfg(feature = "devtools")]
        {
            self.phase_times.simulation += started.elapsed();
        }
        if self.game_screen() != screen
            || std::mem::take(&mut self.level_restarted)
        {
            renderer.capture_wipe_start();
        }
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
        self.hud_art = None;
        self.status_face = StatusFace::default();
        // The original returns to the plain palette on leaving the level.
        self.applied_palette = None;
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
        let map_open =
            self.automap.as_ref().is_some_and(AutomapController::is_open);
        if let Some(message) =
            self.automap.as_mut().and_then(AutomapController::take_message)
        {
            push_game_message(
                &mut self.game_messages,
                message,
                self.show_messages,
            );
        }
        let player_hud = self.runtime.as_ref().and_then(|runtime| {
            runtime.player().map(|(_, player)| (player.inventory(), *player))
        });
        let weapon = self
            .runtime
            .as_ref()
            .filter(|runtime| {
                !runtime.noclip_active() && !map_open && !self.dev.hide_weapon
            })
            .and_then(|runtime| {
                let (level, player) = runtime.player()?;
                let weapon = player.weapon().copied()?;
                let sector = level.point_sector(player.position()).ok()?;
                let light = WeaponLight {
                    light_level: runtime.sector_light(sector)?,
                    light_steps: self
                        .accessibility
                        .light_steps(weapon.extra_light()),
                    flash: self.accessibility.weapon_flash_sprite,
                    fixed_colormap: self.accessibility.fixed_colormap(player),
                    fuzz: player.weapon_fuzz(),
                };
                let offset = weapon.offset_with_bob(
                    runtime.interpolation_alpha(),
                    self.accessibility.weapon_bob_scale(),
                );
                Some((weapon, light, offset))
            });
        if let Some(runtime) = &self.runtime
            && let Some((_, player)) = &player_hud
        {
            self.status_face.advance_to(
                runtime.level_tics(),
                &FaceInput::from_player(player),
            );
        }
        let face = self.status_face.face();
        let intermission = self.showing_page();
        let screen_sprites = self.screen_sprites.next();
        if !intermission
            && let (Some(pictures), Some((weapon, light, offset))) =
                (&self.screen_pictures, weapon)
        {
            crate::weapon_sprite::append(
                screen_sprites,
                pictures,
                &weapon,
                light,
                offset,
                top_right[0],
                screen_blocks,
            );
        }
        let mut hud_top = SCREEN_HEIGHT;
        if !intermission
            && let (Some(hud), Some((inventory, player))) =
                (&self.hud_art, player_hud)
        {
            match screen_blocks {
                2..=10 => {
                    hud.append_status_bar(
                        screen_sprites,
                        top_right[0],
                        inventory,
                        &player,
                        face,
                    );
                    hud_top = STATUS_BAR_TOP;
                }
                11 => {
                    hud_top = hud.append_fullscreen(
                        screen_sprites,
                        top_right[0],
                        &crate::hud::FullscreenHudValues::new(
                            inventory, &player,
                        ),
                    );
                }
                _ => {}
            }
        }
        if let (Some(text), Some(overlay)) =
            (&mut self.screen_text, &mut self.overlay_text)
        {
            if map_open
                && let Some(runtime) = &self.runtime
                && let Some((level, _)) = runtime.player()
            {
                overlay.count(text, level, runtime.level_tics());
            }
            let noclip = self
                .runtime
                .as_ref()
                .is_some_and(RuntimeController::noclip_active);
            let left_lines = self.game_messages.len()
                + usize::from(noclip || self.dev.show_position);
            let left_bottom = GAME_MESSAGE_POSITION[1]
                + left_lines as f32 * GAME_MESSAGE_LINE_SPACING;
            overlay.place(
                text,
                map_open,
                noclip,
                top_right,
                hud_top,
                left_bottom,
            );
        }
        if !intermission && let Some(text) = &mut self.screen_text {
            if let Some(id) = self.loading_message_text {
                let center = screen_space_size(window_size.0, window_size.1);
                text.set_position(id, [center[0] * 0.5, center[1] * 0.5]);
            }
            for (index, id) in self.game_message_text.iter().enumerate() {
                if let Some((message, _)) = self.game_messages.get(index) {
                    text.set_text(*id, &message.text());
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
            if let Some(id) = self.position_text {
                let line = self.game_messages.len() as f32;
                text.set_position(
                    id,
                    [
                        GAME_MESSAGE_POSITION[0],
                        GAME_MESSAGE_POSITION[1]
                            + line * GAME_MESSAGE_LINE_SPACING,
                    ],
                );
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
        if self.title_active() {
            self.advance_title(elapsed);
            input.take_use_request();
            input.take_attack_request();
            input.take_camera_input();
            return None;
        }
        if self.intermission_active() {
            let button = input.take_use_request() | input.take_attack_request();
            // The menu holds the intermission and finale where they are.
            if self.menu_open() {
                self.advance_intermission(false, 0.0);
            } else {
                self.advance_intermission(button, elapsed);
            }
            input.take_camera_input();
            return None;
        }
        if let Some(exit) = self.pending_exit.take() {
            self.start_campaign(exit);
            if self.intermission_active() {
                input.take_use_request();
                input.take_attack_request();
                input.take_camera_input();
                return None;
            }
        }
        let runtime = self.runtime.as_mut()?;
        if let Some(slot) = input.take_weapon_slot() {
            runtime.select_weapon_slot(slot);
        }
        let use_requested = input.take_use_request();
        let attack = input.take_attack_request() | input.attack_held();
        let held = input.held_movement();
        let camera_input = input.take_camera_input();
        let (camera, restarted, exit_request, message) = runtime.update(
            camera_input,
            held,
            use_requested,
            attack,
            elapsed,
            simulate_gameplay,
        );
        for message in message {
            push_game_message(
                &mut self.game_messages,
                message,
                self.show_messages,
            );
        }
        self.level_restarted |= restarted;
        // Rebirth clears the player, the secret exit with it.
        self.did_secret &= !restarted;
        if restarted && let Some((level, body)) = runtime.player() {
            *input = InputState::default();
            if let Some(automap) = &mut self.automap {
                automap.reset_for_new_game(level, body);
            }
        }
        let position_shown = runtime.noclip_active() || self.dev.show_position;
        self.pending_exit = exit_request;
        if let (Some(text), Some(id)) =
            (&mut self.screen_text, self.position_text)
        {
            if position_shown {
                text.set_text(id, &camera_position_line(camera));
            }
            text.set_visible(id, position_shown);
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
        if let Some((level, player)) = runtime.player() {
            renderer.set_view_light(ViewLight {
                extra_light: self.accessibility.light_steps(
                    player.weapon().map_or(0, PlayerWeapon::extra_light),
                ),
                fixed_colormap: self
                    .accessibility
                    .fixed_colormap(player)
                    .map(u32::from),
                fixed_sky: !level
                    .profile()
                    .flags
                    .sky_unaffected_by_invulnerability,
            });
            renderer.set_hall_of_mirrors(level.profile().flags.hall_of_mirrors);
        }
        renderer.set_camera(
            camera.position.to_array(),
            camera.forward.to_array(),
            runtime.level_tics(),
        )?;
        #[cfg(feature = "devtools")]
        {
            self.view_forward = Some(camera.forward);
        }
        let view_tangents = renderer.scene_view_tangents();
        runtime.plane_heights(self.plane_heights.next());
        let plane_heights = self.plane_heights.next().as_slice();
        runtime.sector_lights(self.sector_lights.next());
        let sector_lights = self.sector_lights.next().as_slice();
        if let (Some(world_things), Some((level, _))) =
            (&mut self.world_things, runtime.player())
        {
            #[cfg(feature = "devtools")]
            let started = web_time::Instant::now();
            world_things.sync(
                level,
                runtime.level_tics(),
                ThingFrame {
                    camera_position: camera.position.to_array(),
                    camera_forward: camera.forward.to_array(),
                    view_tangents,
                    plane_heights,
                    sector_lights,
                    interpolation_alpha: runtime.interpolation_alpha(),
                },
                renderer,
            )?;
            #[cfg(feature = "devtools")]
            {
                self.phase_times.sprites += started.elapsed();
            }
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
        if let Some(lights) = self.sector_lights.changed_nonempty() {
            renderer.set_sector_lights(lights)?;
        }
        Ok(())
    }

    /// Draws with the player's PLAYPAL palette, the plain one during the
    /// intermission. The renderer's palettes are rewritten only on a change.
    fn apply_view_palette(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let palette = if self.intermission_active() {
            0
        } else {
            self.runtime.as_ref().and_then(|runtime| runtime.player()).map_or(
                0,
                |(_, body)| {
                    body.view_palette_with(self.accessibility.tint_strength())
                },
            )
        };
        self.apply_palette(palette, renderer)
    }

    /// Shows the next screen with the plain palette, as every screen switch
    /// does, until a level draws with its player's palette again.
    pub(super) fn reset_view_palette(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        self.apply_palette(0, renderer)
    }

    fn apply_palette(
        &mut self,
        palette: u8,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        if self.applied_palette == Some(palette) {
            return Ok(());
        }
        let Some(colours) = self
            .view_palettes
            .get(usize::from(palette))
            .or_else(|| self.view_palettes.first())
        else {
            return Ok(());
        };
        renderer.set_palette(&colours.plain, &colours.lit)?;
        self.applied_palette = Some(palette);
        Ok(())
    }

    /// Blacks out the frame behind a full-screen page, border included, and
    /// restores the border afterwards.
    fn cover_screen(
        &self,
        covers: bool,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        renderer.set_screen_flash(ScreenFlash {
            color: [0.0; 3],
            strength: if covers { 1.0 } else { 0.0 },
        })?;
        let border = self
            .screen_pictures
            .as_ref()
            .filter(|_| !covers && !self.showing_page())
            .and_then(ScreenPictures::border_fill);
        renderer.set_screen_border_fill(border)?;
        Ok(())
    }

    fn finish_screen_frame(
        &mut self,
        elapsed: f32,
        window_size: (u32, u32),
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        self.apply_view_palette(renderer)?;
        let elapsed = if elapsed.is_finite() { elapsed.max(0.0) } else { 0.0 };
        for (_, remaining) in &mut self.game_messages {
            *remaining = (*remaining - elapsed).max(0.0);
        }
        self.game_messages.retain(|(_, remaining)| *remaining > 0.0);

        let covers =
            self.menu.as_ref().is_some_and(MenuController::covers_screen);
        let viewport_width = screen_space_size(window_size.0, window_size.1)[0];
        let output = self.screen_sprites.next();
        let first = output.len();
        if covers {
            output.clear();
        } else if let SessionState::Intermission(intermission) = &mut self.state
        {
            let fit = (viewport_width / 320.0).min(1.0);
            intermission.ui.set_scale([fit, fit]);
            intermission.ui.append_sprites(output);
            centre_page(output.get_mut(first..), viewport_width, fit);
        } else if let SessionState::Title(title) = &self.state {
            title.append(viewport_width, output);
            centre_page(output.get_mut(first..), viewport_width, 1.0);
        }
        if let Some(menu) = &mut self.menu {
            let viewport_width =
                screen_space_size(window_size.0, window_size.1)[0];
            menu.set_viewport_width(viewport_width);
            menu.advance(elapsed, self.screen_sprites.next());
            // Title, intermission and finale pages are pillarboxed in black
            // too.
            let blackout = covers || self.showing_page();
            if blackout != self.screen_covered {
                self.screen_covered = blackout;
                self.cover_screen(blackout, renderer)?;
            }
        }

        if let Some(sprites) = self.screen_sprites.changed() {
            renderer.set_screen_sprites(sprites)?;
        }
        Ok(())
    }
}

/// The `IDMUS` message for the two digits typed: impossible past the last
/// track of the game's music list. Source: `cheat_mus`.
fn music_message(
    scheme: MapNamingScheme,
    first: u8,
    second: u8,
) -> GameMessage {
    let (first, second) = (i32::from(first), i32::from(second));
    let impossible = match scheme {
        MapNamingScheme::Numbered => first * 10 + second > 35,
        MapNamingScheme::Episodes => (first - 1) * 9 + second - 1 > 31,
    };
    if impossible {
        GameMessage::MusicSelectionImpossible
    } else {
        GameMessage::MusicChanged
    }
}

/// The `IDMYPOS` message: the player's angle as a binary angle and its
/// position in fixed point. Source: `cheat_mypos`.
fn position_message(body: &redlink_engine::PlayerBody) -> GameMessage {
    const TURN: f64 = 4_294_967_296.0;
    const FRACTION: f64 = 65_536.0;
    let turns = body.yaw_radians().rem_euclid(std::f64::consts::TAU)
        / std::f64::consts::TAU;
    let position = body.position();
    GameMessage::Position {
        angle: (turns * TURN) as u64 as u32,
        x: (position.x * FRACTION) as i64 as i32,
        y: (position.y * FRACTION) as i64 as i32,
    }
}

/// The free-flight camera's position and angle in decimal map units and
/// degrees. Unlike `IDMYPOS`, the HUD font can't blur its digits (B and 8,
/// D and 0), and it gives the height. `redlink dev snapshot --at` reads it.
fn camera_position_line(camera: Camera) -> String {
    let yaw = (-camera.forward.z).atan2(camera.forward.x).to_degrees();
    let position = camera.position;
    format!(
        "x,y,z=({:.1},{:.1},{:.1}) ang={:.1}",
        position.x,
        -position.z,
        position.y,
        yaw.rem_euclid(360.0)
    )
}

/// Queues `message` when messages are `shown`.
fn push_game_message(
    messages: &mut VecDeque<(GameMessage, f32)>,
    message: GameMessage,
    shown: bool,
) {
    if shown && GAME_MESSAGE_CAPACITY > 0 {
        if messages.len() == GAME_MESSAGE_CAPACITY {
            messages.pop_front();
        }
        messages.push_back((message, GAME_MESSAGE_DURATION_SECONDS));
    }
}

/// Moves a page laid out in the 320 by 200 frame, shrunk by `fit`, to the
/// middle of the viewport.
fn centre_page(
    sprites: Option<&mut [ScreenSprite]>,
    viewport_width: f32,
    fit: f32,
) {
    let offset =
        [(viewport_width - 320.0 * fit) * 0.5, (200.0 - 200.0 * fit) * 0.5];
    for sprite in sprites.into_iter().flatten() {
        sprite.position[0] += offset[0];
        sprite.position[1] += offset[1];
    }
}

#[cfg(test)]
mod page_tests {
    use redlink_render::{ScreenShade, ScreenSprite};

    use super::centre_page;

    fn placed(viewport_width: f32, fit: f32) -> [f32; 2] {
        let mut sprites = [ScreenSprite {
            image: 0,
            position: [0.0, 0.0],
            scale: [fit, fit],
            shade: ScreenShade::Plain,
            framed: false,
        }];
        centre_page(Some(&mut sprites), viewport_width, fit);
        sprites[0].position
    }

    #[test]
    fn pages_sit_in_the_middle_of_wide_and_narrow_screens() {
        assert_eq!(placed(320.0, 1.0), [0.0, 0.0]);
        assert_eq!(placed(420.0, 1.0), [50.0, 0.0]);
        assert_eq!(placed(160.0, 0.5), [0.0, 50.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_free_flight_position_line_reads_back_the_map_position() {
        let pose =
            redlink_render::CameraPose::from_map(856.5, -325.5, 80.0, 3.8, 0.4)
                .unwrap();
        let camera = Camera {
            position: pose.position.into(),
            forward: pose.forward.into(),
        };
        assert_eq!(
            camera_position_line(camera),
            "x,y,z=(856.5,-325.5,80.0) ang=217.7"
        );
    }
}
