use std::sync::Arc;

use redlink_render::{FrameStatus, SurfaceSize, screen_position};
use web_time::Instant;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::events::{
    KeyboardContext, KeyboardEvent, KeyboardRoute, classify_keyboard_route,
    focus_changed, set_mouse_capture,
};
use super::input::cheat_character;
use super::{WindowSession, idle_frame_delay};
use crate::AppError;
use crate::menu::{MenuAction, MenuKind, MenuShortcut, next_screen_blocks};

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
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = [position.x as f32, position.y as f32];
                if self.session.menu_open() && !self.input.mouse_captured {
                    self.session.menu_cursor_moved(self.menu_cursor_position());
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                let pressed = event.state == ElementState::Pressed;
                let code = match event.physical_key {
                    PhysicalKey::Code(code) => Some(code),
                    _ => None,
                };
                if pressed && self.session.editing_name() {
                    let repeats = code == Some(KeyCode::Backspace);
                    if is_synthetic || (event.repeat && !repeats) {
                        return Ok(false);
                    }
                    let action =
                        self.session.name_key(code, event.text.as_deref());
                    return self.apply_menu_action(action);
                }
                let route = classify_keyboard_route(
                    KeyboardEvent {
                        code,
                        pressed,
                        repeat: event.repeat,
                        synthetic: is_synthetic,
                    },
                    KeyboardContext {
                        has_scene: self.session.has_scene(),
                        intermission: self.session.intermission_active(),
                        title: self.session.title_active(),
                        menu: self.session.menu_kind(),
                        double_escape_quits: self.double_escape_quits
                            || self
                                .redlink_settings
                                .dev
                                .active()
                                .double_escape_quits,
                        mouse_captured: self.input.mouse_captured,
                        automap_open: self
                            .session
                            .automap
                            .as_ref()
                            .is_some_and(
                                crate::automap::AutomapController::is_open,
                            ),
                    },
                );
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
                    KeyboardRoute::ToggleMessages => self.toggle_messages(),
                    KeyboardRoute::MenuShortcut(shortcut) => {
                        self.open_menu_shortcut(shortcut);
                    }
                    KeyboardRoute::ToggleDetail => self.session.toggle_detail(),
                    KeyboardRoute::CycleGamma => {
                        self.session.cycle_gamma(&mut self.renderer);
                        self.window.request_redraw();
                    }
                    KeyboardRoute::ChangeHudSize(direction) => {
                        self.session
                            .change_view_size(&mut self.renderer, direction);
                        self.window.request_redraw();
                    }
                    KeyboardRoute::ForwardGameplayKey { code, pressed } => {
                        if pressed
                            && let Some(character) = cheat_character(code)
                        {
                            self.session.cheat_character(character);
                        }
                        let handled =
                            self.session.automap.as_mut().is_some_and(
                                |automap| automap.set_key(code, pressed),
                            );
                        if !pressed || !handled {
                            self.input.set_key(code, pressed);
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.session.menu_open() =>
            {
                let vertical = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(point) => point.y as f32,
                };
                if vertical != 0.0 {
                    self.session.menu_scroll(vertical < 0.0);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.session.menu_open() => {
                let point = self.menu_cursor_position();
                let action = self.session.menu_click(point);
                return self.apply_menu_action(action);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed, ..
            } if self.session.title_active() => {
                self.open_menu(MenuKind::Doom);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if self.session.intermission_active() => {
                self.input.gameplay.set_action(
                    redlink_input::Action::Attack,
                    state == ElementState::Pressed,
                );
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed, ..
            } if self.session.has_scene() && !self.input.mouse_captured => {
                set_mouse_capture(&self.window, &mut self.input, true);
            }
            WindowEvent::MouseInput { state, button, .. }
                if self.session.has_scene() =>
            {
                self.input
                    .set_mouse_button(button, state == ElementState::Pressed);
            }
            _ => {}
        }
        Ok(false)
    }

    fn draw(&mut self) -> Result<(), AppError> {
        let now = Instant::now();
        let frame_time = now.duration_since(self.last_frame);
        self.last_frame = now;
        if let Some(fps) = self.fps_counter.record(frame_time) {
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
        #[cfg(feature = "devtools")]
        if let Some(report) = &mut self.frame_report
            && let Some(turn) = report.record(
                now,
                frame_time,
                &mut self.renderer,
                self.session.view_forward(),
                || self.session.fight_report(),
            )?
        {
            self.input.gameplay.add_yaw(turn);
        }
        #[cfg(feature = "devtools")]
        if let Some(report) = &self.frame_report {
            if report.fires() {
                let attack = redlink_input::Action::Attack;
                self.input.gameplay.set_action(attack, true);
            }
            if report.god() {
                self.session.hold_god_mode();
            }
        }
        let size = self.renderer.surface_size();
        // The original runs no game tics while the screen melts.
        let melting = self.melt.is_some();
        let simulate_gameplay = super::simulation_runs(
            self.freeze,
            self.session.menu_open(),
            melting,
        );
        let elapsed =
            if melting { 0.0 } else { frame_time.as_secs_f32().min(0.1) };
        if let Some(loading) = &mut self.loading {
            // Present nothing rather than an empty frame before the artwork.
            if !loading.composed() {
                return Ok(());
            }
            loading.draw(&mut self.renderer)?;
        } else {
            self.session.show_level_switches(self.freeze);
            self.session.update(
                &mut self.input.gameplay,
                elapsed,
                simulate_gameplay,
                (size.width, size.height),
                &mut self.renderer,
            )?;
            #[cfg(feature = "devtools")]
            if let Some(report) = &mut self.frame_report {
                report.add_phases(self.session.take_phase_times());
            }
        }
        self.advance_wipe(frame_time.as_secs_f32().min(0.1));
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

    fn apply_menu_action(
        &mut self,
        action: Option<MenuAction>,
    ) -> Result<bool, AppError> {
        match action {
            Some(MenuAction::Resume) => {
                self.close_menu_and_resume();
                Ok(false)
            }
            Some(MenuAction::NewGame { episode, skill }) => {
                self.session.close_menu();
                self.input.clear_gameplay();
                set_mouse_capture(&self.window, &mut self.input, false);
                self.pending_new_game = Some((episode, skill));
                Ok(false)
            }
            Some(MenuAction::ToggleNoclip) => {
                self.session.toggle_noclip();
                Ok(false)
            }
            Some(MenuAction::ToggleText(option)) => {
                self.redlink_settings.shown_text.toggle(option);
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::SetPlayerName(name)) => {
                self.redlink_settings.player_name = name;
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ToggleGhostMonsters) => {
                self.ghost_monsters = !self.ghost_monsters;
                self.session.set_ghost_monsters(self.ghost_monsters);
                Ok(false)
            }
            Some(MenuAction::ToggleCompatibility(option)) => {
                use crate::menu::CompatibilityOption;
                match option {
                    CompatibilityOption::GhostMonsters => {
                        self.ghost_monsters = !self.ghost_monsters;
                        self.session.set_ghost_monsters(self.ghost_monsters);
                    }
                    option => {
                        let Some(flag) =
                            option.flag_mut(&mut self.compatibility)
                        else {
                            return Ok(false);
                        };
                        *flag = !*flag;
                        self.session
                            .set_compatibility_flags(self.compatibility);
                    }
                }
                Ok(false)
            }
            Some(MenuAction::ToggleAlwaysRun) => {
                self.settings.always_run = !self.settings.always_run;
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ToggleMouselook) => {
                self.settings.mouselook = !self.settings.mouselook;
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ToggleInvertMouse) => {
                self.settings.invert_mouse = !self.settings.invert_mouse;
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ToggleScreenMelt) => {
                self.settings.screen_melt = !self.settings.screen_melt;
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ToggleVsync) => {
                self.redlink_settings.vsync = !self.redlink_settings.vsync;
                self.set_vsync(self.redlink_settings.vsync);
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ToggleStretchSky) => {
                let stretch_sky = &mut self.redlink_settings.stretch_sky;
                *stretch_sky = !*stretch_sky;
                self.apply_settings();
                Ok(false)
            }
            #[cfg(feature = "devtools")]
            Some(MenuAction::ToggleDev(option)) => {
                use crate::settings::DevOption;
                let dev = &mut self.redlink_settings.dev;
                match option {
                    DevOption::FreeFlight => self.session.toggle_noclip(),
                    DevOption::Freeze => {
                        self.freeze = !self.freeze && self.session.has_scene();
                    }
                    DevOption::ShowPosition => {
                        dev.show_position = !dev.show_position;
                    }
                    DevOption::RendererInfo => {
                        dev.renderer_info = !dev.renderer_info;
                    }
                    DevOption::HideWeapon => {
                        dev.hide_weapon = !dev.hide_weapon;
                    }
                    DevOption::DoubleEscapeQuits => {
                        dev.double_escape_quits = !dev.double_escape_quits;
                    }
                }
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ChangeAccessibility { option, increase }) => {
                self.redlink_settings.accessibility.change(option, increase);
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ChangeGamma { brighter }) => {
                self.session.change_gamma(&mut self.renderer, brighter);
                Ok(false)
            }
            Some(MenuAction::ToggleFieldOfView) => {
                self.redlink_settings.change_field_of_view(true);
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ChangeFieldOfView { wider }) => {
                self.redlink_settings.change_field_of_view(wider);
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::ChangeHudSize) => {
                self.session.cycle_view_size(&mut self.renderer);
                Ok(false)
            }
            Some(MenuAction::ToggleMessages) => {
                self.toggle_messages();
                Ok(false)
            }
            Some(MenuAction::ChangeScreenSize { larger }) => {
                let blocks = self.renderer.screen_blocks();
                let direction = i16::from(next_screen_blocks(blocks, larger))
                    - i16::from(blocks);
                self.session.change_view_size(&mut self.renderer, direction);
                Ok(false)
            }
            Some(MenuAction::ChangeMouseSensitivity { faster }) => {
                self.settings.change_mouse_sensitivity(faster);
                self.apply_settings();
                Ok(false)
            }
            Some(MenuAction::EndGame) => {
                self.session.close_menu();
                self.input.clear_gameplay();
                set_mouse_capture(&self.window, &mut self.input, false);
                self.session.end_game(&mut self.renderer)?;
                Ok(false)
            }
            Some(MenuAction::Quit) => Ok(true),
            None => Ok(false),
        }
    }

    /// Shows or hides game messages and says which. Source:
    /// `M_ChangeMessages`.
    fn toggle_messages(&mut self) {
        self.settings.show_messages = !self.settings.show_messages;
        self.apply_settings();
        self.session.announce_messages(self.settings.show_messages);
    }

    fn open_menu_shortcut(&mut self, shortcut: MenuShortcut) {
        self.open_menu(MenuKind::Doom);
        self.session.open_menu_shortcut(shortcut);
    }

    fn open_menu(&mut self, kind: MenuKind) {
        self.input.clear_gameplay();
        if let Some(automap) = self.session.automap.as_mut() {
            automap.clear_held_keys();
        }
        set_mouse_capture(&self.window, &mut self.input, false);
        self.session.open_menu(kind);
    }

    pub(super) fn close_menu_and_resume(&mut self) {
        self.session.close_menu();
        if self.focused && self.session.in_game() {
            set_mouse_capture(&self.window, &mut self.input, true);
        }
    }
}
