//! Keyboard, relative mouse motion and focus handling for the game window.

use tracing::warn;
use winit::keyboard::KeyCode;
use winit::window::{CursorGrabMode, Window};

use super::input::WindowInput;
use crate::automap::AutomapController;
use crate::menu::{MenuKind, MenuShortcut};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyboardRoute {
    Ignore,
    OpenMenu(MenuKind),
    CloseMenu,
    CloseWindow,
    ReleaseMouse,
    MenuKey(KeyCode),
    ChangeHudSize(i16),
    /// Steps to the next gamma correction level (F11).
    CycleGamma,
    /// Turns game messages on or off (F8).
    ToggleMessages,
    /// Opens the classic menu at a function key's page (F1, F10).
    MenuShortcut(MenuShortcut),
    /// F7 outside a game, which only refuses: the switch and the oof sound.
    EndGameRefused,
    /// Toggles the detail level (F5).
    ToggleDetail,
    /// F6.
    Quicksave,
    /// F9.
    Quickload,
    ForwardGameplayKey {
        code: KeyCode,
        pressed: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KeyboardEvent {
    pub(super) code: Option<KeyCode>,
    pub(super) pressed: bool,
    pub(super) repeat: bool,
    pub(super) synthetic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KeyboardContext {
    pub(super) has_scene: bool,
    /// Whether the intermission or finale is showing; the menu and the
    /// function keys work there too.
    pub(super) intermission: bool,
    /// Whether the title screen is showing; any key opens the menu there.
    pub(super) title: bool,
    pub(super) menu: Option<MenuKind>,
    pub(super) double_escape_quits: bool,
    pub(super) mouse_captured: bool,
    /// Whether the automap is open; it takes the screen-size keys to zoom.
    pub(super) automap_open: bool,
}

/// Classifies a physical key event without changing window, menu, or map state.
pub(super) fn classify_keyboard_route(
    event: KeyboardEvent,
    context: KeyboardContext,
) -> KeyboardRoute {
    if event.pressed && (event.repeat || event.synthetic) {
        return KeyboardRoute::Ignore;
    }

    if !event.pressed {
        return if context.menu.is_some() {
            KeyboardRoute::Ignore
        } else {
            forward_gameplay_key(event.code, false)
        };
    }

    let in_game = context.has_scene || context.intermission;
    let menu_screen = in_game || context.title;
    if menu_screen {
        match event.code {
            Some(KeyCode::Escape) => match context.menu {
                Some(MenuKind::Doom) if context.double_escape_quits => {
                    return KeyboardRoute::CloseWindow;
                }
                Some(MenuKind::Doom) => {
                    return KeyboardRoute::MenuKey(KeyCode::Escape);
                }
                Some(MenuKind::Debug) => return KeyboardRoute::CloseMenu,
                None => return KeyboardRoute::OpenMenu(MenuKind::Doom),
            },
            Some(KeyCode::F12) if context.has_scene => match context.menu {
                Some(MenuKind::Debug) => return KeyboardRoute::CloseMenu,
                None => return KeyboardRoute::OpenMenu(MenuKind::Debug),
                Some(MenuKind::Doom) => return KeyboardRoute::Ignore,
            },
            _ => {}
        }
    }

    if context.menu.is_some() {
        return event
            .code
            .map_or(KeyboardRoute::Ignore, KeyboardRoute::MenuKey);
    }

    if in_game && !context.automap_open {
        match event.code {
            Some(KeyCode::Equal | KeyCode::NumpadAdd) => {
                return KeyboardRoute::ChangeHudSize(1);
            }
            Some(KeyCode::Minus | KeyCode::NumpadSubtract) => {
                return KeyboardRoute::ChangeHudSize(-1);
            }
            _ => {}
        }
    }

    if menu_screen {
        match event.code {
            Some(KeyCode::F11) => return KeyboardRoute::CycleGamma,
            Some(KeyCode::F8) => return KeyboardRoute::ToggleMessages,
            Some(KeyCode::F1) => {
                return KeyboardRoute::MenuShortcut(MenuShortcut::Help);
            }
            Some(KeyCode::F4) => {
                return KeyboardRoute::MenuShortcut(MenuShortcut::SoundVolume);
            }
            Some(KeyCode::F5) => return KeyboardRoute::ToggleDetail,
            Some(KeyCode::F6) => return KeyboardRoute::Quicksave,
            Some(KeyCode::F9) => return KeyboardRoute::Quickload,
            Some(KeyCode::F10) => {
                return KeyboardRoute::MenuShortcut(MenuShortcut::Quit);
            }
            // Outside a game, End Game does nothing.
            Some(KeyCode::F7) if in_game => {
                return KeyboardRoute::MenuShortcut(MenuShortcut::EndGame);
            }
            Some(KeyCode::F7) => return KeyboardRoute::EndGameRefused,
            _ => {}
        }
    }

    // Source: `G_Responder` on `GS_DEMOSCREEN`.
    if context.title {
        return KeyboardRoute::OpenMenu(MenuKind::Doom);
    }

    if event.code == Some(KeyCode::Escape) {
        return if context.mouse_captured {
            KeyboardRoute::ReleaseMouse
        } else {
            KeyboardRoute::CloseWindow
        };
    }

    forward_gameplay_key(event.code, true)
}

fn forward_gameplay_key(code: Option<KeyCode>, pressed: bool) -> KeyboardRoute {
    code.map_or(KeyboardRoute::Ignore, |code| {
        KeyboardRoute::ForwardGameplayKey { code, pressed }
    })
}

pub(super) fn set_mouse_capture(
    window: &Window,
    input: &mut WindowInput,
    captured: bool,
) {
    let result = if captured {
        window
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
    } else {
        window.set_cursor_grab(CursorGrabMode::None)
    };
    match result {
        Ok(()) => {
            window.set_cursor_visible(!captured);
            input.mouse_captured = captured;
            input.gameplay.clear_look();
        }
        Err(error) => warn!(%error, captured, "could not change mouse capture"),
    }
}

pub(super) fn focus_changed(
    window: &Window,
    input: &mut WindowInput,
    automap: Option<&mut AutomapController>,
    focused: bool,
) {
    if focused {
        if input.focus_gained() {
            set_mouse_capture(window, input, true);
        }
    } else {
        input.focus_lost();
        if let Some(automap) = automap {
            automap.clear_held_keys();
        }
        set_mouse_capture(window, input, false);
    }
}
