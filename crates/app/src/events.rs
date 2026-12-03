//! Keyboard, relative mouse motion and focus handling for the game window.

use tracing::warn;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window};

use crate::automap::AutomapController;
use crate::controls::InputState;

pub(super) fn set_mouse_capture(
    window: &Window,
    input: &mut InputState,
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
            input.look_x = 0.0;
            input.look_y = 0.0;
        }
        Err(error) => warn!(%error, captured, "could not change mouse capture"),
    }
}

pub(super) fn focus_changed(
    window: &Window,
    input: &mut InputState,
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

/// Routes physical keys and reports whether Escape should close the window.
pub(super) fn handle_key(
    window: &Window,
    input: &mut InputState,
    mut automap: Option<&mut AutomapController>,
    event: KeyEvent,
    is_synthetic: bool,
) -> bool {
    let pressed = event.state == ElementState::Pressed;
    if pressed && (event.repeat || is_synthetic) {
        return false;
    }
    let PhysicalKey::Code(code) = event.physical_key else {
        return false;
    };
    if code == KeyCode::Escape && pressed {
        if input.mouse_captured {
            set_mouse_capture(window, input, false);
            return false;
        }
        return true;
    }
    let handled =
        automap.as_mut().is_some_and(|map| map.set_key(code, pressed));
    if !pressed || !handled {
        input.set_key(code, pressed);
    }
    false
}
