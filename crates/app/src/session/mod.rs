//! The running map as the renderer sees it: the scene, the simulation or
//! noclip camera driving it, the automap, and the renderer inputs they
//! change from frame to frame.

mod cheats;
mod hud_values;
mod intermission;
mod intermission_ui;
mod messages;
mod music;
mod overlay_text;
mod progress;
mod saved;
mod setup;
mod status_bars;
mod title;

pub(crate) use music::{LevelSong, LineSongs, MusicSelection};
pub(crate) use progress::Progress;
pub(crate) use saved::{SavedPlay, SavedSession};

#[cfg(feature = "devtools")]
use glam::Vec3;
use std::sync::Arc;

use redlink_definitions::{GameDefinitions, GameMessage, MapNamingScheme};
use redlink_engine::{CheatInput, LevelOptions, PlayerInventory, PlayerWeapon};
use redlink_input::{Action, InputState};
use redlink_render::mesh::{MapScene, PlaneKind, TextureShift, WaterView};
use redlink_render::{
    CameraPose, Renderer, ScreenFlash, ScreenSprite, ViewLight,
    screen_position, screen_space_size,
};
use redlink_resources::{LumpName, ResourceStore, StatusBarWidget};

use intermission::SessionState;
use messages::GameMessages;
use overlay_text::OverlayText;
use status_bars::{LARGEST_VIEW_SIZE, StatusBars};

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
#[cfg(not(target_arch = "wasm32"))]
use crate::menu::SaveMessage;
use crate::menu::{
    MenuAction, MenuController, MenuKind, MenuShortcut, next_gamma,
};
use crate::presentation_sounds::PresentationSounds;
use crate::screen::ScreenPictures;
use crate::settings::{DevSettings, RedlinkSettings, Settings};
use crate::ui::{ScreenUi, ScreenUiId};
use crate::weapon_sprite::WeaponLight;
use redlink_render::ViewPalette;
use redlink_scene::{
    SectorColormaps, SkyFires, ThingFrame, WaterColormaps, WorldThingSprites,
    lighting_sector, water_view,
};
use redlink_ui::{HudArt, SCREEN_HEIGHT, STATUS_BAR_TOP, StatusFace};

/// Which palette the renderer draws with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AppliedPalette {
    /// That of `PLAYPAL` with this number, through a colormap of deep water.
    Game(u8, Option<usize>),
    /// The one that a map names for its ending.
    Ending,
}

pub(super) struct Session {
    scene: Option<MapScene>,
    runtime: Option<RuntimeController>,
    world_things: Option<WorldThingSprites>,
    /// Every PLAYPAL palette, plain and lit.
    view_palettes: Vec<ViewPalette>,
    /// What the renderer draws with; `None` sends it again.
    applied_palette: Option<AppliedPalette>,
    /// Direction the world was last drawn facing, for frame statistics.
    #[cfg(feature = "devtools")]
    view_forward: Option<Vec3>,
    /// CPU time spent since frame statistics last took it.
    #[cfg(feature = "devtools")]
    phase_times: PhaseTimes,
    pub(super) automap: Option<AutomapController>,
    plane_heights: FrameValue<f32>,
    sector_lights: FrameValue<i32>,
    /// Where the camera is in deep water.
    water_view: WaterView,
    water_colormaps: WaterColormaps,
    sector_colormaps: SectorColormaps,
    sky_fires: SkyFires,
    /// The one of `water_colormaps` that the camera sees through, if any.
    water_colormap: Option<usize>,
    texture_scrolls: FrameValue<TextureShift>,
    batch_materials: FrameValue<usize>,
    /// Virtual-screen pictures placed this frame.
    screen_sprites: FrameValue<ScreenSprite>,
    /// Live text overlays using the mounted IWAD's font.
    screen_text: Option<ScreenUi>,
    /// Doom-font main menu, drawn after the world and automap.
    menu: Option<MenuController>,
    /// Interface sounds for this frame, such as intermission and menu sounds.
    presentation_sounds: PresentationSounds,
    loading_message_text: Option<[ScreenUiId; 2]>,
    messages: GameMessages,
    accessibility: Accessibility,
    /// The developer switches in force.
    dev: DevSettings,
    /// Whether a full-screen page blacks out the frame.
    screen_covered: bool,
    /// The free-flight camera's position line, shown while it flies.
    position_text: Option<ScreenUiId>,
    overlay_text: Option<OverlayText>,
    hud_art: Option<HudArt>,
    /// Those of a WAD, if it has some.
    status_bars: Option<StatusBars>,
    status_face: StatusFace,
    resources: Option<Arc<ResourceStore>>,
    map_name: Option<LumpName>,
    edition: Option<&'static str>,
    map_naming_scheme: Option<MapNamingScheme>,
    /// The song that IDMUS or a line chose in place of the level's own, until
    /// the level changes or restarts.
    song: Option<LevelSong>,
    line_songs: LineSongs,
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
    progress: Progress,
}

pub(super) struct CampaignTransition {
    pub(super) resources: Arc<ResourceStore>,
    pub(super) map: LumpName,
    pub(super) options: LevelOptions,
    pub(super) inventory: Option<PlayerInventory>,
    pub(super) show_loading_message: bool,
    pub(super) progress: Progress,
    /// The saved game to go on from, made with the same `options`.
    pub(super) saved: Option<SavedPlay>,
}

impl Session {
    pub(crate) fn take_sound_events(
        &mut self,
    ) -> impl Iterator<Item = (redlink_engine::SoundEvent, [f64; 2], f64)> + use<>
    {
        let listener = self.sound_listener();
        self.runtime
            .as_mut()
            .map(RuntimeController::take_sound_events)
            .into_iter()
            .flatten()
            .filter_map(move |event| Some((event, listener?.0, listener?.1)))
    }

    /// Current listener position and facing, or `None` without a level.
    ///
    /// Read every frame, so sounds keep following the player when no new
    /// sound starts.
    pub(crate) fn sound_listener(&self) -> Option<([f64; 2], f64)> {
        self.runtime.as_ref().map(RuntimeController::sound_listener)
    }

    pub(crate) fn sound_map_eight(&self) -> bool {
        self.map_name.is_some_and(|name| {
            name.as_str() == "MAP08"
                || matches!(
                    redlink_definitions::parse_episode_map(name.as_str()),
                    Some((_, 8))
                )
        })
    }

    /// Current map position of a sound origin, or `None` when it has none.
    pub(crate) fn sound_origin_position(
        &self,
        origin: redlink_engine::SoundOrigin,
    ) -> Option<redlink_engine::MapPoint> {
        self.runtime.as_ref()?.sound_origin_position(origin)
    }

    pub(crate) fn resource_store(&self) -> Option<Arc<ResourceStore>> {
        self.resources.as_ref().map(Arc::clone)
    }

    /// The definitions of the game that is mounted.
    pub(super) fn definitions(&self) -> &'static GameDefinitions {
        self.resources
            .as_ref()
            .map_or_else(GameDefinitions::builtin, |it| it.game_definitions())
    }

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

    /// The loading screen of a new game on `map`, built from the mounted
    /// resources.
    pub(super) fn new_game_loading_art(
        &self,
        map: LumpName,
    ) -> Option<crate::loading::LoadingComposition> {
        let resources = self.resources.as_deref()?;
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

    /// Goes on with what the game remembers of the maps before.
    pub(super) fn keep_progress(&mut self, progress: Progress) {
        self.progress.did_secret |= progress.did_secret;
        self.progress.finished_maps.extend(progress.finished_maps);
    }

    pub(super) fn take_campaign_transition(
        &mut self,
    ) -> Option<CampaignTransition> {
        self.pending_campaign.take()
    }

    pub(super) fn show_map_loading_message(&mut self, map: LumpName) {
        let Some((text, [id, stage])) =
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
        text.set_text(stage, "");
        text.set_visible(stage, true);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn set_map_loading_status(&mut self, status: &str) -> bool {
        let Some((text, [_, stage])) =
            self.screen_text.as_mut().zip(self.loading_message_text)
        else {
            return false;
        };
        text.set_text(stage, status)
    }

    pub(super) fn clear_map_loading_message(&mut self) {
        if let (Some(text), Some(ids)) =
            (&mut self.screen_text, self.loading_message_text)
        {
            for id in ids {
                text.set_visible(id, false);
            }
        }
    }

    /// Queues an interface sound for the next frame.
    pub(super) fn queue_presentation_sound(
        &mut self,
        effect: redlink_definitions::SoundEffect,
    ) {
        self.presentation_sounds.push(effect);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn take_presentation_sounds(
        &mut self,
    ) -> Vec<redlink_definitions::SoundEffect> {
        let mut sounds = self.presentation_sounds.take();
        if let Some(menu) = &mut self.menu {
            sounds.extend(menu.take_sounds());
        }
        sounds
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

    /// Shows `text` in the open menu, as a message or question about saves.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn show_save_message(&mut self, page: SaveMessage, text: &str) {
        if let Some(menu) = &mut self.menu {
            menu.show_save_message(page, text);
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
        self.queue_presentation_sound(redlink_definitions::SoundEffect::Switch);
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
        let free_flight = self.noclip_active();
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

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn announce(&mut self, message: GameMessage) {
        self.messages.push(message);
    }

    /// Reports messages turned on or off; the report shows either way.
    /// Source: `M_ChangeMessages`.
    pub(super) fn announce_messages(&mut self, shown: bool) {
        let message = if shown {
            GameMessage::MessagesOn
        } else {
            GameMessage::MessagesOff
        };
        self.messages.push_always(message);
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
        if let Some(bars) = &mut self.status_bars {
            bars.text.shown = redlink.shown_text;
            if !redlink.shown_text.last_commands {
                bars.text.commands.clear();
            }
            bars.text.renderer_shown = redlink.dev.active().renderer_info;
        }
        self.messages.set_enabled(settings.show_messages);
        self.accessibility = redlink.accessibility;
        self.dev = redlink.dev.active();
        if let Some(runtime) = &mut self.runtime {
            runtime.set_always_run(settings.always_run);
            runtime.set_always_allow_fists(settings.always_allow_fists);
            runtime.set_mouselook(settings.mouselook);
            runtime.set_lookstrafe(settings.lookstrafe);
            runtime.set_double_click_use(settings.double_click_use);
            runtime.set_view_bob(redlink.accessibility.view_bob_scale());
            runtime
                .set_flickering_lights(redlink.accessibility.flickering_lights);
        }
        if let Some(menu) = &mut self.menu {
            menu.show_messages(settings.show_messages);
            menu.show_mouse_sensitivity(settings.mouse_sensitivity);
            menu.show_options_field_of_view(redlink.field_of_view_degrees);
            menu.show_always_run(settings.always_run);
            menu.show_always_allow_fists(settings.always_allow_fists);
            menu.show_screen_melt(settings.screen_melt);
            menu.show_mouselook(settings.mouselook);
            menu.show_lookstrafe(settings.lookstrafe);
            menu.show_double_click_use(settings.double_click_use);
            menu.show_invert_mouse(settings.invert_mouse);
            menu.show_vsync(redlink.vsync);
            menu.show_field_of_view(redlink.field_of_view_degrees);
            menu.show_redlink_settings(redlink);
        }
    }

    pub(super) fn show_binding_capture(&mut self, action: Option<Action>) {
        if let Some(menu) = &mut self.menu {
            menu.show_binding_capture(action);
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
        self.messages.push(message);
    }

    pub(super) fn change_view_size(
        &mut self,
        renderer: &mut Renderer<'_>,
        direction: i16,
    ) {
        let largest = i16::from(self.largest_view_size());
        let blocks = (i16::from(renderer.screen_blocks()) + direction)
            .clamp(2, largest) as u8;
        self.set_view_size(renderer, blocks);
    }

    fn set_view_size(&mut self, renderer: &mut Renderer<'_>, blocks: u8) {
        renderer.set_screen_blocks(blocks);
        if let Some(menu) = &mut self.menu {
            menu.show_hud_size(blocks);
        }
    }

    /// The largest view size: more than usual with a WAD that has more than
    /// three status bars.
    fn largest_view_size(&self) -> u8 {
        let resources = self.resources.as_deref();
        resources.map_or(LARGEST_VIEW_SIZE, status_bars::largest_view_size)
    }

    /// The largest view size that the menus lead to. Theirs ends before the
    /// one without a HUD, but a WAD may show a bar there, too.
    pub(super) fn largest_menu_view_size(&self) -> u8 {
        let resources = self.resources.as_deref();
        match resources.and_then(ResourceStore::status_bars) {
            Some(_) => self.largest_view_size(),
            None => LARGEST_VIEW_SIZE - 1,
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
        self.messages.push(GameMessage::Gamma(renderer.gamma()));
    }

    /// Steps the view size up, wrapping from the largest to the smallest.
    pub(super) fn cycle_view_size(&mut self, renderer: &mut Renderer<'_>) {
        let largest = renderer.screen_blocks() >= self.largest_view_size();
        self.change_view_size(renderer, if largest { i16::MIN / 2 } else { 1 });
    }

    /// Updates the right-aligned FPS overlay without changing its anchor.
    pub(super) fn set_fps(&mut self, fps: u32) {
        if let (Some(text), Some(overlay)) =
            (&mut self.screen_text, &self.overlay_text)
        {
            overlay.set_fps(text, fps);
        }
        if let Some(bars) = &mut self.status_bars {
            bars.text.fps = fps;
        }
    }

    #[cfg(feature = "devtools")]
    pub(super) fn set_renderer_info(&mut self, info: &str) {
        if let (Some(text), Some(overlay)) =
            (&mut self.screen_text, &self.overlay_text)
        {
            overlay.set_renderer(text, info);
        }
        if let Some(bars) = &mut self.status_bars {
            info.clone_into(&mut bars.text.renderer);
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
        self.advance_status_face();
        let map_open = self.map_open();
        // The size can come from a game with more status bars than this one.
        if self.resources.is_some()
            && renderer.screen_blocks() > self.largest_view_size()
        {
            self.set_view_size(renderer, LARGEST_VIEW_SIZE);
        }
        renderer.set_status_bar_height(
            self.status_bar_height(renderer.screen_blocks()),
        );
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
        if map_open && !self.map_open() {
            self.screen_sprites.next().clear();
            self.prepare_screen_overlays(window_size, renderer.screen_blocks());
        }
        if self.game_screen() != screen
            || std::mem::take(&mut self.level_restarted)
            || self.take_title_melt()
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
        self.texture_scrolls.clear();
        self.sky_fires = SkyFires::default();
        self.batch_materials.clear();
        self.screen_sprites.clear();
        self.screen_text = None;
        self.messages.release();
        self.hud_art = None;
        self.status_bars = None;
        self.status_face = StatusFace::default();
        // The original returns to the plain palette on leaving the level.
        self.applied_palette = None;
        renderer.clear_scene();
        renderer.set_surface_visibility(false);
        renderer.set_screen_border_fill(None)?;
        Ok(())
    }

    /// Draws what lies over the world: the weapon, the HUD and the text.
    fn prepare_screen_overlays(
        &mut self,
        window_size: (u32, u32),
        screen_blocks: u8,
    ) {
        if let Some(message) =
            self.automap.as_mut().and_then(AutomapController::take_message)
        {
            self.messages.push(message);
        }
        let top_right = screen_position(
            [window_size.0 as f32, 0.0],
            window_size.0,
            window_size.1,
        );
        self.replace_text(screen_blocks);
        if self.showing_page() {
            self.place_overlay_text(top_right, SCREEN_HEIGHT);
            return;
        }
        self.append_weapon(top_right[0], screen_blocks);
        let hud_top = self.append_hud(top_right[0], screen_blocks);
        self.place_overlay_text(top_right, hud_top);
        self.append_screen_text(screen_space_size(
            window_size.0,
            window_size.1,
        ));
    }

    fn advance_status_face(&mut self) {
        if let Some(runtime) = &self.runtime
            && let Some((_, player)) = runtime.player()
        {
            self.status_face.advance_to(
                runtime.level_tics(),
                &hud_values::face_input(player),
            );
        }
    }

    fn map_open(&self) -> bool {
        self.automap.as_ref().is_some_and(AutomapController::is_open)
    }

    fn noclip_active(&self) -> bool {
        self.runtime.as_ref().is_some_and(RuntimeController::noclip_active)
    }

    fn append_weapon(&mut self, screen_width: f32, screen_blocks: u8) {
        if self.noclip_active() || self.map_open() || self.dev.hide_weapon {
            return;
        }
        let (Some(pictures), Some(runtime)) =
            (&self.screen_pictures, &self.runtime)
        else {
            return;
        };
        let Some((weapon, light)) = weapon_in_light(
            runtime,
            self.accessibility,
            self.water_view,
            &self.sector_colormaps,
        ) else {
            return;
        };
        let offset = weapon.offset_with_bob(
            runtime.interpolation_alpha(),
            self.accessibility.weapon_bob_scale(),
        );
        let view_height = match self.status_bar_height(screen_blocks) {
            Some(rows) => SCREEN_HEIGHT - f32::from(rows),
            None if screen_blocks <= 10 => STATUS_BAR_TOP,
            None => SCREEN_HEIGHT,
        };
        let position = crate::weapon_sprite::weapon_position(
            screen_width,
            screen_blocks,
            view_height,
            offset.map(|offset| offset as f32),
        );
        crate::weapon_sprite::append(
            self.screen_sprites.next(),
            pictures,
            &weapon,
            light,
            position,
            |table| self.world_things.as_ref()?.frame_translucency(table),
        );
    }

    /// The rows that a WAD's status bar for the view size takes from the view.
    fn status_bar_height(&self, screen_blocks: u8) -> Option<u8> {
        self.status_bars.as_ref()?.height(screen_blocks)
    }

    /// Draws the HUD that goes with the view size and returns its top.
    fn append_hud(&mut self, screen_width: f32, screen_blocks: u8) -> f32 {
        let map_open = self.map_open();
        let (Some(hud), Some(pictures), Some(runtime)) =
            (&self.hud_art, &self.screen_pictures, &self.runtime)
        else {
            return SCREEN_HEIGHT;
        };
        let Some((level, player)) = runtime.player() else {
            return SCREEN_HEIGHT;
        };
        let sprites = self.screen_sprites.next();
        let shown = status_bars::Shown {
            level,
            player,
            level_tics: runtime.level_tics(),
            part_of_tic: runtime.interpolation_alpha() as f32,
            pictures,
            face: self.status_face.face(),
            screen_width,
            map_open,
            message: self.messages.newest(),
        };
        if let Some(bars) = &mut self.status_bars
            && let Some(top) = bars.append(sprites, screen_blocks, &shown)
        {
            return top;
        }
        let values = hud_values::hud_values(player);
        match screen_blocks {
            2..=10 => {
                let face = self.status_face.face();
                hud.append_status_bar(sprites, screen_width, &values, face);
                STATUS_BAR_TOP
            }
            11 => hud.append_fullscreen(sprites, screen_width, &values),
            _ => SCREEN_HEIGHT,
        }
    }

    /// Hides the text that a WAD's status bar shows by itself.
    fn replace_text(&mut self, screen_blocks: u8) {
        let bars = self.status_bars.as_ref().filter(|_| !self.showing_page());
        let widgets = bars.map_or(&[][..], |it| it.widgets(screen_blocks));
        self.messages.set_replaced(widgets.contains(&StatusBarWidget::Message));
        if let Some(overlay) = &mut self.overlay_text {
            overlay.replace_with(widgets);
        }
    }

    /// Whether Redlink's own line tells where the camera is.
    fn position_line_shown(&self) -> bool {
        let widget = StatusBarWidget::Coordinates;
        let overlay = self.overlay_text.as_ref();
        self.position_shown()
            && !overlay.is_some_and(|it| it.is_replaced(widget))
    }

    fn position_shown(&self) -> bool {
        self.noclip_active() || self.dev.show_position
    }

    fn place_overlay_text(&mut self, top_right: [f32; 2], hud_top: f32) {
        let map_open = self.map_open();
        let noclip = self.noclip_active();
        let position_lines = usize::from(self.position_line_shown());
        let world_tics = self
            .runtime
            .as_ref()
            .filter(|_| self.dev.show_world_tics && !self.showing_page())
            .map(RuntimeController::level_tics);
        let (Some(text), Some(overlay)) =
            (&mut self.screen_text, &mut self.overlay_text)
        else {
            return;
        };
        if map_open
            && let Some(runtime) = &self.runtime
            && let Some((level, _)) = runtime.player()
        {
            overlay.count(text, level, runtime.level_tics());
        }
        overlay.place_world_tics(
            text,
            world_tics,
            self.messages.position_below(position_lines),
        );
        let [_, left_bottom] = self
            .messages
            .position_below(position_lines + usize::from(world_tics.is_some()));
        overlay.place(text, map_open, noclip, top_right, hud_top, left_bottom);
    }

    fn append_screen_text(&mut self, [width, height]: [f32; 2]) {
        let position_shown = self.position_line_shown();
        let Some(text) = &mut self.screen_text else { return };
        if let Some([id, stage]) = self.loading_message_text {
            text.set_position(id, [width * 0.5, height * 0.5]);
            text.set_position(stage, [width * 0.5, height * 0.5 + 12.0]);
        }
        self.messages.place(text);
        if let Some(id) = self.position_text {
            text.set_position(id, self.messages.position_below(0));
            text.set_visible(id, position_shown);
        }
        text.append_sprites(self.screen_sprites.next());
    }

    /// Advances the screen showing, and returns the camera of a level.
    fn advance_runtime(
        &mut self,
        input: &mut InputState,
        elapsed: f32,
        simulate_gameplay: bool,
    ) -> Option<Camera> {
        if self.title_active() {
            self.advance_title(elapsed);
            input.discard_requests();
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
            input.discard_requests();
            return None;
        }
        if let Some(exit) = self.pending_exit.take() {
            self.start_campaign(exit);
            if self.intermission_active() {
                input.discard_requests();
                return None;
            }
        }
        self.advance_level(input, elapsed, simulate_gameplay)
    }

    fn advance_level(
        &mut self,
        input: &mut InputState,
        elapsed: f32,
        simulate_gameplay: bool,
    ) -> Option<Camera> {
        let runtime = self.runtime.as_mut()?;
        let was_alive =
            runtime.player().is_some_and(|(_, body)| body.is_alive());
        if let Some(slot) = input.take_weapon_slot() {
            runtime.select_weapon_slot(slot);
            if let Some(bars) = &mut self.status_bars
                && bars.text.shown.last_commands
            {
                bars.text.commands.choose_slot(slot);
            }
        }
        let use_requested = input.take_use_request();
        let attack = input.take_attack_request() | input.attack_held();
        let held = input.held_movement();
        let camera_input = runtime.sample_mouse(input);
        let outcome = runtime.update(
            camera_input,
            held,
            use_requested,
            attack,
            elapsed,
            simulate_gameplay,
        );
        if was_alive
            && runtime.player().is_some_and(|(_, body)| !body.is_alive())
            && let Some(automap) = &mut self.automap
        {
            automap.close_on_death();
        }
        if let Some(bars) = &mut self.status_bars
            && bars.text.shown.last_commands
        {
            bars.text.commands.add(runtime.tic_commands());
        }
        for message in outcome.messages {
            self.messages.push(message);
        }
        self.pending_exit = outcome.exit_request;
        if outcome.restarted {
            self.level_restarted = true;
            self.song = None;
            // Rebirth clears the player, the secret exit with it.
            self.progress.did_secret = false;
            if let Some((level, body)) = runtime.player() {
                *input = InputState::default();
                if let Some(automap) = &mut self.automap {
                    automap.reset_for_new_game(level, body);
                }
            }
        }
        for change in outcome.music_changes {
            self.change_music(change);
        }
        self.show_camera_position(outcome.camera);
        Some(outcome.camera)
    }

    fn show_camera_position(&mut self, camera: Camera) {
        let shown = self.position_shown();
        if let Some(bars) = &mut self.status_bars {
            let [x, y, z] = camera.position.to_array();
            bars.text.position = shown.then_some([x, -z, y]);
        }
        let (Some(text), Some(id)) =
            (&mut self.screen_text, self.position_text)
        else {
            return;
        };
        if shown {
            text.set_text(id, &camera_position_line(camera));
        }
    }

    /// Sends the level as it looks now to the renderer.
    fn sync_world_frame(
        &mut self,
        camera: Camera,
        window_size: (u32, u32),
        elapsed: f32,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        self.sync_view(camera, renderer)?;
        let Some(runtime) = &self.runtime else { return Ok(()) };
        runtime.plane_heights(self.plane_heights.next());
        runtime.sector_lights(self.sector_lights.next());
        if let Some(scene) = &self.scene
            && let Some((level, _)) = runtime.player()
        {
            let heights = self.plane_heights.next();
            let pose = camera_pose(camera);
            self.water_view = water_view(scene, level, &pose, heights);
            self.water_colormap =
                self.water_colormaps.at(level, &pose, self.water_view);
            scene.add_deep_water(
                self.water_view,
                heights,
                self.sector_lights.next(),
            );
            scene.set_sector_colormaps(
                self.sector_colormaps.first_rows(level),
                self.sector_lights.next(),
            );
            runtime.texture_scrolls(
                scene,
                self.water_view,
                self.texture_scrolls.next(),
            );
        }
        self.sync_things(camera, renderer)?;
        if let Some(heights) = self.plane_heights.changed_nonempty() {
            renderer.set_plane_heights(heights)?;
            if let Some(automap) = &mut self.automap {
                automap.mark_dirty();
            }
        }
        self.sync_automap(window_size, elapsed, renderer)?;
        self.sync_materials(renderer)?;
        if let Some(lights) = self.sector_lights.changed_nonempty() {
            renderer.set_sector_lights(lights)?;
        }
        if let Some(scrolls) = self.texture_scrolls.changed_nonempty() {
            renderer.set_texture_scrolls(scrolls)?;
        }
        if let Some(runtime) = &self.runtime {
            renderer.set_sky_time(runtime.smooth_level_seconds());
            self.sky_fires.burn(runtime.level_tics(), renderer)?;
        }
        Ok(())
    }

    fn sync_view(
        &mut self,
        camera: Camera,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let Some(runtime) = &self.runtime else { return Ok(()) };
        if let Some((level, player)) = runtime.player() {
            let flags = level.profile().flags;
            renderer.set_view_light(ViewLight {
                extra_light: self.accessibility.light_steps(
                    player.weapon().map_or(0, PlayerWeapon::extra_light),
                ),
                fixed_colormap: self
                    .accessibility
                    .fixed_colormap(player)
                    .map(u32::from),
                // QUIRK: the sky keeps its colours under invulnerability, as
                // in `R_DrawPlanes`. Switched by
                // `sky_unaffected_by_invulnerability`.
                fixed_sky: !flags.sky_unaffected_by_invulnerability,
            });
            renderer.set_hall_of_mirrors(flags.hall_of_mirrors);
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
        Ok(())
    }

    fn sync_things(
        &mut self,
        camera: Camera,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let (Some(world_things), Some(runtime)) =
            (&mut self.world_things, &self.runtime)
        else {
            return Ok(());
        };
        let Some((level, _)) = runtime.player() else { return Ok(()) };
        #[cfg(feature = "devtools")]
        let started = web_time::Instant::now();
        world_things.sync(
            level,
            runtime.level_tics(),
            ThingFrame {
                camera: camera_pose(camera),
                water_view: self.water_view,
                view_tangents: renderer.scene_view_tangents(),
                plane_heights: self.plane_heights.next().as_slice(),
                sector_lights: self.sector_lights.next().as_slice(),
                sector_colormaps: &self.sector_colormaps,
                interpolation_alpha: runtime.interpolation_alpha(),
            },
            renderer,
        )?;
        #[cfg(feature = "devtools")]
        {
            self.phase_times.sprites += started.elapsed();
        }
        Ok(())
    }

    fn sync_automap(
        &mut self,
        window_size: (u32, u32),
        elapsed: f32,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let (Some(automap), Some((level, body))) = (
            &mut self.automap,
            self.runtime.as_ref().and_then(RuntimeController::player),
        ) else {
            return Ok(());
        };
        automap.update(
            level,
            body,
            window_size,
            f64::from(elapsed),
            renderer,
            self.screen_sprites.next(),
        )?;
        let minimap = self.status_bars.as_ref().and_then(|it| it.minimap);
        automap.update_small(level, body, minimap, renderer)?;
        Ok(())
    }

    /// Switches animated textures, pressed switches and changed flats.
    fn sync_materials(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let (Some(scene), Some(runtime)) = (&self.scene, &self.runtime) else {
            return Ok(());
        };
        scene.batch_materials(
            runtime.level_seconds(),
            self.water_view,
            |line| runtime.switch_toggled(line),
            |plane| {
                let (level, _) = runtime.player()?;
                match plane.kind {
                    PlaneKind::Floor => level.floor_flat(plane.sector),
                    PlaneKind::Ceiling => level.ceiling_flat(plane.sector),
                }
            },
            self.batch_materials.next(),
        );
        if let Some(materials) = self.batch_materials.changed() {
            renderer.set_batch_materials(materials)?;
        }
        Ok(())
    }

    /// Draws with the player's PLAYPAL palette, the plain one during the
    /// intermission but for an ending that has its own, and through the
    /// colormap of deep water. The renderer's palettes are rewritten only on
    /// a change.
    fn apply_view_palette(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        if let SessionState::Intermission(state) = &self.state {
            let Some(ending) = state.ending_palette() else {
                return self.reset_view_palette(renderer);
            };
            if self.applied_palette != Some(AppliedPalette::Ending) {
                let colors = self.view_palettes.first().map_or_else(
                    || ending.clone(),
                    |game| ending.with_sector_colormaps(game),
                );
                renderer.set_palette(&colors.plain, &colors.lit)?;
                self.applied_palette = Some(AppliedPalette::Ending);
            }
            return Ok(());
        }
        let palette = self
            .runtime
            .as_ref()
            .and_then(|runtime| runtime.player())
            .map_or(0, |(_, body)| {
                body.view_palette_with(self.accessibility.tint_strength())
            });
        self.apply_palette((palette, self.water_colormap), renderer)
    }

    /// Shows the next screen with the plain palette, as every screen switch
    /// does, until a level draws with its player's palette again.
    pub(super) fn reset_view_palette(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        self.apply_palette((0, None), renderer)
    }

    fn apply_palette(
        &mut self,
        palette: (u8, Option<usize>),
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let (index, colormap) = palette;
        let applied = Some(AppliedPalette::Game(index, colormap));
        if self.applied_palette == applied {
            return Ok(());
        }
        let pick = |palettes: &[ViewPalette]| {
            palettes
                .get(usize::from(index))
                .or_else(|| palettes.first())
                .cloned()
        };
        let Some(level) = pick(&self.view_palettes) else { return Ok(()) };
        let water = colormap
            .and_then(|colormap| self.water_colormaps.palettes(colormap))
            .and_then(pick);
        let colours = water.map(|water| water.with_sector_colormaps(&level));
        let colours = colours.unwrap_or(level);
        renderer.set_palette(&colours.plain, &colours.lit)?;
        self.applied_palette = applied;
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
        self.messages.advance(elapsed);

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

fn camera_pose(camera: Camera) -> CameraPose {
    CameraPose {
        position: camera.position.to_array(),
        forward: camera.forward.to_array(),
    }
}

/// The player's weapon and the light it is held in.
fn weapon_in_light(
    runtime: &RuntimeController,
    accessibility: Accessibility,
    water_view: WaterView,
    sector_colormaps: &SectorColormaps,
) -> Option<(PlayerWeapon, WeaponLight)> {
    let (level, player) = runtime.player()?;
    let weapon = player.weapon().copied()?;
    let sector = level.point_sector(player.position()).ok()?;
    let lit_by = lighting_sector(level, sector, water_view);
    let light = WeaponLight {
        light_level: level
            .light_on_bodies(lit_by, |id| runtime.sector_light(id))?,
        first_row: sector_colormaps.first_row(level.sector(sector)?),
        light_steps: accessibility.light_steps(weapon.extra_light()),
        flash: accessibility.weapon_flash_sprite,
        fixed_colormap: accessibility.fixed_colormap(player),
        fuzz: player.weapon_fuzz(),
    };
    Some((weapon, light))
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
            part: None,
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod transition_tests;
