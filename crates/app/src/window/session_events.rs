//! Handles one session's window events, menu actions and frames.

use std::sync::Arc;
use std::time::Duration;

#[cfg(feature = "devtools")]
use redlink_input::Action;
use redlink_render::{FrameStatus, SurfaceSize, screen_position};
use web_time::Instant;
use winit::event::{
    ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::events::{
    KeyboardContext, KeyboardEvent, KeyboardRoute, classify_keyboard_route,
    focus_changed, set_mouse_capture,
};
use super::input::typed_character;
use super::{WindowSession, idle_frame_delay};
use crate::AppError;
use crate::audio;
use crate::automap::AutomapController;
use crate::menu::{
    CompatibilityOption, MenuAction, MenuKind, MenuShortcut, next_screen_blocks,
};
#[cfg(feature = "devtools")]
use crate::settings::DevOption;
use crate::settings::{RedlinkSettings, Settings};
use redlink_definitions::SoundEffect;

/// Pause before a confirmed quit closes the window, which is 105 tics at 35 a
/// second so the quit sound can finish. Source: `M_QuitResponse`.
const QUIT_PAUSE: Duration = Duration::from_millis(3000);

impl WindowSession {
    /// Returns true if the window should close.
    pub(super) fn handle_event(
        &mut self,
        event: WindowEvent,
    ) -> Result<bool, AppError> {
        match event {
            WindowEvent::CloseRequested => return Ok(true),
            WindowEvent::RedrawRequested => self.draw()?,
            WindowEvent::Resized(size) => {
                self.renderer.resize(SurfaceSize::new(size.width, size.height));
                self.retry_at = None;
                #[cfg(not(target_arch = "wasm32"))]
                self.observe_window_size(size);
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                focus_changed(
                    &self.window,
                    &mut self.input,
                    self.session.automap.as_mut(),
                    focused,
                );
                self.last_frame = Instant::now();
            }
            _ if self.quit_at.is_some() => return Ok(false),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = [position.x as f32, position.y as f32];
                if self.session.menu_open() && !self.input.mouse_captured {
                    self.session.menu_cursor_moved(self.menu_cursor_position());
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                return self.handle_key(&event, is_synthetic);
            }
            WindowEvent::MouseWheel { delta, .. } => self.handle_wheel(delta),
            WindowEvent::MouseInput { state, button, .. } => {
                return self.handle_mouse_button(
                    button,
                    state == ElementState::Pressed,
                );
            }
            _ => {}
        }
        Ok(false)
    }

    fn handle_key(
        &mut self,
        event: &KeyEvent,
        synthetic: bool,
    ) -> Result<bool, AppError> {
        let pressed = event.state == ElementState::Pressed;
        let code = match event.physical_key {
            PhysicalKey::Code(code) => Some(code),
            _ => None,
        };
        if let Some(action) = self.binding_capture {
            if !pressed || synthetic || event.repeat {
                return Ok(false);
            }
            if let Some(code) = code {
                if code == KeyCode::Escape {
                    self.finish_binding_capture();
                } else if crate::bindings::can_bind_key(code) {
                    self.redlink_settings.bindings.rebind_key(action, code);
                    self.input
                        .bindings
                        .clone_from(&self.redlink_settings.bindings);
                    self.finish_binding_capture();
                }
            }
            return Ok(false);
        }
        if pressed && self.session.editing_name() {
            let repeats = code == Some(KeyCode::Backspace);
            if synthetic || (event.repeat && !repeats) {
                return Ok(false);
            }
            let action = self.session.name_key(code, event.text.as_deref());
            return self.apply_menu_action(action);
        }
        let route = classify_keyboard_route(
            KeyboardEvent { code, pressed, repeat: event.repeat, synthetic },
            self.keyboard_context(),
        );
        self.follow_keyboard_route(route)
    }

    fn keyboard_context(&self) -> KeyboardContext {
        let dev = self.redlink_settings.dev.active();
        KeyboardContext {
            has_scene: self.session.has_scene(),
            intermission: self.session.intermission_active(),
            title: self.session.title_active(),
            menu: self.session.menu_kind(),
            double_escape_quits: self.double_escape_quits
                || dev.double_escape_quits,
            mouse_captured: self.input.mouse_captured,
            automap_open: self
                .session
                .automap
                .as_ref()
                .is_some_and(AutomapController::is_open),
        }
    }

    fn follow_keyboard_route(
        &mut self,
        route: KeyboardRoute,
    ) -> Result<bool, AppError> {
        match route {
            KeyboardRoute::Ignore => {}
            KeyboardRoute::OpenMenu(kind) => self.open_menu(kind),
            KeyboardRoute::CloseMenu => self.close_menu_and_resume(),
            KeyboardRoute::CloseWindow => return Ok(true),
            KeyboardRoute::ReleaseMouse => {
                set_mouse_capture(&self.window, &mut self.input, false);
            }
            KeyboardRoute::MenuKey(code) => {
                let action = self.session.menu_key(code);
                return self.apply_menu_action(action);
            }
            KeyboardRoute::ToggleMessages => {
                self.toggle_messages();
                self.session.queue_presentation_sound(SoundEffect::Switch);
            }
            KeyboardRoute::EndGameRefused => {
                self.session.queue_presentation_sound(SoundEffect::Switch);
                self.session.queue_presentation_sound(SoundEffect::Grunt);
            }
            KeyboardRoute::MenuShortcut(shortcut) => {
                self.open_menu_shortcut(shortcut);
            }
            KeyboardRoute::ToggleDetail => self.session.toggle_detail(),
            // Browser builds have no folder to save in.
            #[cfg(target_arch = "wasm32")]
            KeyboardRoute::Quicksave | KeyboardRoute::Quickload => {}
            #[cfg(not(target_arch = "wasm32"))]
            KeyboardRoute::Quicksave => self.ask_quicksave(),
            #[cfg(not(target_arch = "wasm32"))]
            KeyboardRoute::Quickload => self.ask_quickload(),
            KeyboardRoute::CycleGamma => {
                self.session.cycle_gamma(&mut self.renderer);
                self.window.request_redraw();
            }
            KeyboardRoute::ChangeHudSize(direction) => {
                self.session.queue_presentation_sound(SoundEffect::StoneMove);
                self.session.change_view_size(&mut self.renderer, direction);
                self.window.request_redraw();
            }
            KeyboardRoute::ForwardGameplayKey { code, pressed } => {
                self.forward_gameplay_key(code, pressed);
            }
        }
        Ok(false)
    }

    /// Offers the key to the cheats, then the automap, then the player. The
    /// player gets every release, so no key stays held.
    fn forward_gameplay_key(&mut self, code: KeyCode, pressed: bool) {
        if pressed && let Some(character) = typed_character(code) {
            self.session.cheat_character(character);
        }
        let handled = self
            .session
            .automap
            .as_mut()
            .is_some_and(|automap| automap.set_key(code, pressed));
        if !pressed || !handled {
            self.input.set_key(code, pressed);
        }
    }

    fn handle_wheel(&mut self, delta: MouseScrollDelta) {
        let vertical = match delta {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(point) => point.y as f32,
        };
        if self.session.menu_open() && vertical != 0.0 {
            self.session.menu_scroll(vertical < 0.0);
        }
    }

    fn handle_mouse_button(
        &mut self,
        button: MouseButton,
        pressed: bool,
    ) -> Result<bool, AppError> {
        if pressed && let Some(action) = self.binding_capture {
            self.redlink_settings.bindings.rebind_mouse_button(action, button);
            self.input.bindings.clone_from(&self.redlink_settings.bindings);
            self.finish_binding_capture();
            return Ok(false);
        }
        let left = button == MouseButton::Left;
        if pressed && left && self.session.menu_open() {
            let point = self.menu_cursor_position();
            let action = self.session.menu_click(point);
            return self.apply_menu_action(action);
        }
        if pressed && self.session.title_active() {
            self.open_menu(MenuKind::Doom);
        } else if left && self.session.intermission_active() {
            self.input.set_mouse_button(button, pressed, false);
        } else if self.session.has_scene() {
            if pressed && !self.input.mouse_captured {
                set_mouse_capture(&self.window, &mut self.input, true);
            } else {
                self.input.set_mouse_button(button, pressed, true);
            }
        }
        Ok(false)
    }

    fn finish_binding_capture(&mut self) {
        self.binding_capture = None;
        self.session.show_binding_capture(None);
        self.apply_settings();
    }

    fn draw(&mut self) -> Result<(), AppError> {
        let now = Instant::now();
        let frame_time = now.duration_since(self.last_frame);
        self.last_frame = now;
        self.update_frame_rate(frame_time);
        #[cfg(feature = "devtools")]
        self.update_frame_report(now, frame_time)?;
        let elapsed = frame_time.as_secs_f32().min(0.1);
        if let Some(loading) = &mut self.loading {
            // Present nothing rather than an empty frame before the artwork.
            if !loading.composed() {
                return Ok(());
            }
            loading.draw(&mut self.renderer)?;
        } else {
            self.update_session(elapsed)?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let settings = &self.redlink_settings;
            self.audio.set_volumes([
                settings.master_volume,
                settings.music_volume,
                settings.effects_volume,
            ]);
            self.audio.sync(self.session.selected_music(true));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(store) = self.session.resource_store() {
            for effect in self.session.take_presentation_sounds() {
                self.audio.play_game_effect(
                    Arc::clone(&store),
                    effect,
                    None,
                    [1.0; 2],
                    redlink_definitions::SoundPriority::Interface,
                );
            }
            let map_eight = self.session.sound_map_eight();
            for (event, listener, facing) in self.session.take_sound_events() {
                let position = event.position.map(|point| [point.x, point.y]);
                let gain = match position {
                    Some(position) => redlink_audio::spatial_gains_for_level(
                        listener, facing, position, map_eight,
                    ),
                    None => Some([1.0, 1.0]),
                };
                let Some(gain) = gain else { continue };
                let played = self.audio.play_game_effect(
                    Arc::clone(&store),
                    event.effect,
                    audio::mixer_origin(event.origin),
                    gain,
                    event.effect.priority(),
                );
                if let Some(played) = played {
                    self.audio.track(played, event.origin, position, gain, now);
                }
            }
        }
        // Gains follow sources only while the world advances; a menu or the
        // melt keeps the gains they last had.
        #[cfg(not(target_arch = "wasm32"))]
        if super::simulation_runs(
            self.freeze,
            self.session.menu_open(),
            self.melt.is_some(),
        ) && let Some(listener) = self.session.sound_listener()
        {
            let session = &self.session;
            let cut_on_removal = self.compatibility.sounds_cut_on_removal;
            self.audio.update_positional(
                now,
                listener,
                cut_on_removal,
                session.sound_map_eight(),
                |origin| {
                    session
                        .sound_origin_position(origin)
                        .map(|point| [point.x, point.y])
                },
            );
        }
        self.advance_wipe(elapsed);
        let status = self.renderer.draw(|| {
            // Wayland aligns future redraw requests with compositor frame callbacks.
            if !self.measures_frames {
                self.window.pre_present_notify();
            }
        })?;
        if status == FrameStatus::Lost {
            self.renderer.recreate_surface(Arc::clone(&self.window))?;
        }
        self.retry_at =
            idle_frame_delay(status).map(|delay| Instant::now() + delay);
        Ok(())
    }

    fn update_frame_rate(&mut self, frame_time: Duration) {
        let Some(fps) = self.fps_counter.record(frame_time) else { return };
        self.session.set_fps(fps);
        #[cfg(feature = "devtools")]
        if self.frame_report.is_none() {
            self.session.set_renderer_info(
                &redlink_devtools::frame_stats::renderer_info(
                    &self.renderer.adapter().backend,
                    self.renderer.take_culling_stats(),
                ),
            );
        }
    }

    /// Records the last frame for `redlink dev frame-stats`, and plays as it
    /// asks: turning, firing or in god mode.
    #[cfg(feature = "devtools")]
    fn update_frame_report(
        &mut self,
        now: Instant,
        frame_time: Duration,
    ) -> Result<(), AppError> {
        let Some(report) = &mut self.frame_report else { return Ok(()) };
        let turn = report.record(
            now,
            frame_time,
            &mut self.renderer,
            self.session.view_forward(),
            || self.session.fight_report(),
        )?;
        if let Some(turn) = turn {
            self.input.gameplay.add_yaw(turn);
        }
        if report.fires() {
            self.input.gameplay.set_action(Action::Attack, true);
        }
        if report.god() {
            self.session.hold_god_mode();
        }
        Ok(())
    }

    fn update_session(&mut self, elapsed: f32) -> Result<(), AppError> {
        let size = self.renderer.surface_size();
        // The original runs no game tics while the screen melts.
        let melting = self.melt.is_some();
        let simulate_gameplay = super::simulation_runs(
            self.freeze,
            self.session.menu_open(),
            melting,
        );
        self.session.show_level_switches(self.freeze);
        self.session.update(
            &mut self.input.gameplay,
            if melting { 0.0 } else { elapsed },
            simulate_gameplay,
            (size.width, size.height),
            &mut self.renderer,
        )?;
        #[cfg(feature = "devtools")]
        if let Some(report) = &mut self.frame_report {
            report.add_phases(self.session.take_phase_times());
        }
        Ok(())
    }

    /// Starts the melt once a captured screen's replacement is drawn, and
    /// steps it.
    fn advance_wipe(&mut self, elapsed: f32) {
        if let Some(melt) = &mut self.melt {
            if melt.advance(elapsed) {
                self.melt = None;
                self.renderer.set_wipe(None);
            } else {
                self.renderer.set_wipe(Some(melt.distances()));
            }
        } else if !self.settings.screen_melt {
            self.renderer.set_wipe(None);
        } else if self.renderer.has_wipe_start()
            && self.loading.is_none()
            && !self.loading_for_new_game
        {
            let size = self.renderer.surface_size();
            let melt = crate::wipe::Melt::new(
                (size.width, size.height),
                &mut self.random,
            );
            self.renderer.set_wipe(Some(melt.distances()));
            self.melt = Some(melt);
        }
    }

    fn menu_cursor_position(&self) -> [f32; 2] {
        let window = self.window.inner_size();
        let surface = self.renderer.surface_size();
        let [x, y] = self.cursor_position;
        screen_position(
            [
                x * surface.width as f32 / window.width.max(1) as f32,
                y * surface.height as f32 / window.height.max(1) as f32,
            ],
            surface.width,
            surface.height,
        )
    }

    /// Does what the menu asked for. Returns true if the window should close.
    fn apply_menu_action(
        &mut self,
        action: Option<MenuAction>,
    ) -> Result<bool, AppError> {
        match action {
            Some(MenuAction::BeginRebind(action)) => {
                self.binding_capture = Some(action);
                self.input.clear_gameplay();
                self.session.show_binding_capture(Some(action));
            }
            Some(MenuAction::Quit) => return Ok(self.begin_quit()),
            Some(action) => self.run_menu_action(action)?,
            None => {}
        }
        Ok(false)
    }

    /// Starts the pause that lets the quit sound play, and returns true when
    /// the window should close now, which it does without effects. Source:
    /// `M_QuitResponse`, which waits 105 tics.
    fn begin_quit(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.audio.effects_enabled() {
            self.quit_at = Some(Instant::now() + QUIT_PAUSE);
            return false;
        }
        true
    }

    fn run_menu_action(&mut self, action: MenuAction) -> Result<(), AppError> {
        match action {
            MenuAction::BeginRebind(action) => {
                self.binding_capture = Some(action);
                self.input.clear_gameplay();
                self.session.show_binding_capture(Some(action));
            }
            MenuAction::Resume => self.close_menu_and_resume(),
            MenuAction::NewGame { map, skill } => {
                self.close_menu_and_release_mouse();
                self.pending_new_game = Some((map, skill));
            }
            MenuAction::EndGame => {
                self.close_menu_and_release_mouse();
                self.session.end_game(&mut self.renderer)?;
            }
            #[cfg(target_arch = "wasm32")]
            MenuAction::Quicksave | MenuAction::Quickload => {}
            #[cfg(not(target_arch = "wasm32"))]
            MenuAction::Quicksave => {
                self.close_menu_and_resume();
                self.quicksave();
            }
            #[cfg(not(target_arch = "wasm32"))]
            MenuAction::Quickload => {
                self.close_menu_and_resume();
                self.quickload();
            }
            // Handled by the caller, which closes the window.
            MenuAction::Quit => {}
            MenuAction::ToggleNoclip => self.session.toggle_noclip(),
            MenuAction::ToggleGhostMonsters => self.toggle_ghost_monsters(),
            MenuAction::ToggleCompatibility(option) => {
                self.toggle_compatibility(option);
            }
            #[cfg(feature = "devtools")]
            MenuAction::ToggleDev(option) => self.toggle_dev_option(option),
            MenuAction::ToggleMessages => self.toggle_messages(),
            MenuAction::ToggleAlwaysAllowFists => {
                self.change_settings(|settings| {
                    settings.always_allow_fists = !settings.always_allow_fists;
                })
            }
            MenuAction::ToggleAlwaysRun => self.change_settings(|settings| {
                settings.always_run = !settings.always_run;
            }),
            MenuAction::ToggleDoubleClickUse => {
                self.change_settings(|settings| {
                    settings.double_click_use = !settings.double_click_use;
                });
            }
            MenuAction::ToggleLookstrafe => self.change_settings(|settings| {
                settings.lookstrafe = !settings.lookstrafe;
            }),
            MenuAction::ToggleMouselook => self.change_settings(|settings| {
                settings.mouselook = !settings.mouselook;
            }),
            MenuAction::ToggleInvertMouse => self.change_settings(|settings| {
                settings.invert_mouse = !settings.invert_mouse;
            }),
            MenuAction::ToggleScreenMelt => self.change_settings(|settings| {
                settings.screen_melt = !settings.screen_melt;
            }),
            MenuAction::ChangeVolume { volume, increase } => self
                .change_redlink_settings(|settings| {
                    let value = settings.volume_mut(volume);
                    *value = if increase {
                        value.saturating_add(5).min(100)
                    } else {
                        value.saturating_sub(5)
                    };
                }),
            MenuAction::ChangeMouseSensitivity { faster } => self
                .change_settings(|settings| {
                    settings.change_mouse_sensitivity(faster);
                }),
            MenuAction::ToggleText(option) => {
                self.change_redlink_settings(|settings| {
                    settings.shown_text.toggle(option);
                });
            }
            MenuAction::SetPlayerName(name) => {
                self.change_redlink_settings(|settings| {
                    settings.player_name = name;
                });
            }
            MenuAction::ToggleVsync => {
                self.change_redlink_settings(|settings| {
                    settings.vsync = !settings.vsync;
                });
                self.set_vsync(self.redlink_settings.vsync);
            }
            MenuAction::ToggleConfirmQuicksave => {
                self.change_redlink_settings(|settings| {
                    settings.confirm_quicksave = !settings.confirm_quicksave;
                });
            }
            MenuAction::ToggleDynamicSky => {
                self.change_redlink_settings(|settings| {
                    settings.dynamic_sky = !settings.dynamic_sky;
                });
            }
            MenuAction::ToggleStretchSky => {
                self.change_redlink_settings(|settings| {
                    settings.stretch_sky = !settings.stretch_sky;
                });
            }
            MenuAction::ChangeAccessibility { option, increase } => {
                self.change_redlink_settings(|settings| {
                    settings.accessibility.change(option, increase);
                });
            }
            MenuAction::ToggleFieldOfView => {
                self.change_redlink_settings(|settings| {
                    settings.change_field_of_view(true);
                });
            }
            MenuAction::ChangeFieldOfView { wider } => {
                self.change_redlink_settings(|settings| {
                    settings.change_field_of_view(wider);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            MenuAction::ChangeWindowSize { larger } => {
                self.change_redlink_settings(|settings| {
                    settings.window_size = settings.window_size.next(larger);
                });
                self.apply_window_size(self.redlink_settings.window_size);
            }
            MenuAction::ChangeGamma { brighter } => {
                self.session.change_gamma(&mut self.renderer, brighter);
            }
            MenuAction::ChangeHudSize => {
                self.session.cycle_view_size(&mut self.renderer);
            }
            MenuAction::ChangeScreenSize { larger } => {
                let blocks = self.renderer.screen_blocks();
                let largest = self.session.largest_menu_view_size();
                let next = next_screen_blocks(blocks, larger, largest);
                let direction = i16::from(next) - i16::from(blocks);
                self.session.change_view_size(&mut self.renderer, direction);
            }
        }
        Ok(())
    }

    fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.apply_settings();
    }

    fn change_redlink_settings(
        &mut self,
        change: impl FnOnce(&mut RedlinkSettings),
    ) {
        change(&mut self.redlink_settings);
        self.apply_settings();
    }

    fn toggle_ghost_monsters(&mut self) {
        self.ghost_monsters = !self.ghost_monsters;
        self.session.set_ghost_monsters(self.ghost_monsters);
    }

    fn toggle_compatibility(&mut self, option: CompatibilityOption) {
        if let Some(flag) = option.flag_mut(&mut self.compatibility) {
            *flag = !*flag;
            self.session.set_compatibility_flags(self.compatibility);
        } else {
            self.toggle_ghost_monsters();
        }
    }

    #[cfg(feature = "devtools")]
    fn toggle_dev_option(&mut self, option: DevOption) {
        let dev = &mut self.redlink_settings.dev;
        match option {
            DevOption::FreeFlight => self.session.toggle_noclip(),
            DevOption::Freeze => {
                self.freeze = !self.freeze && self.session.has_scene();
            }
            DevOption::ShowPosition => dev.show_position = !dev.show_position,
            DevOption::RendererInfo => dev.renderer_info = !dev.renderer_info,
            DevOption::ShowWorldTics => {
                dev.show_world_tics = !dev.show_world_tics
            }
            DevOption::HideWeapon => dev.hide_weapon = !dev.hide_weapon,
            DevOption::DoubleEscapeQuits => {
                dev.double_escape_quits = !dev.double_escape_quits;
            }
        }
        self.apply_settings();
    }

    /// Shows or hides game messages and says which. Source:
    /// `M_ChangeMessages`.
    fn toggle_messages(&mut self) {
        self.change_settings(|settings| {
            settings.show_messages = !settings.show_messages;
        });
        self.session.announce_messages(self.settings.show_messages);
    }

    fn open_menu_shortcut(&mut self, shortcut: MenuShortcut) {
        self.open_menu(MenuKind::Doom);
        self.session.open_menu_shortcut(shortcut);
    }

    pub(super) fn open_menu(&mut self, kind: MenuKind) {
        self.input.clear_gameplay();
        if let Some(automap) = self.session.automap.as_mut() {
            automap.clear_held_keys();
        }
        set_mouse_capture(&self.window, &mut self.input, false);
        self.session.open_menu(kind);
    }

    fn close_menu_and_release_mouse(&mut self) {
        self.session.close_menu();
        self.input.clear_gameplay();
        set_mouse_capture(&self.window, &mut self.input, false);
    }

    pub(super) fn close_menu_and_resume(&mut self) {
        self.session.close_menu();
        if self.focused && self.session.in_game() {
            set_mouse_capture(&self.window, &mut self.input, true);
        }
    }
}
