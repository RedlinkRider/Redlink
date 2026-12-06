//! Physical gameplay bindings and window capture state.

use redlink_input::{Action, InputState};
use winit::keyboard::KeyCode;

#[derive(Debug, Default)]
pub(crate) struct WindowInput {
    pub(crate) gameplay: InputState,
    pub(crate) mouse_captured: bool,
    /// Focus loss dropped a capture that should resume on focus gain.
    pub(crate) resume_capture: bool,
}

impl WindowInput {
    /// Drops held actions and pending input before the window releases capture.
    pub(crate) fn focus_lost(&mut self) {
        self.clear_gameplay();
        self.resume_capture |= self.mouse_captured;
    }

    /// Reports, once, whether a capture dropped by focus loss should resume.
    pub(crate) fn focus_gained(&mut self) -> bool {
        std::mem::take(&mut self.resume_capture)
    }

    pub(crate) fn clear_gameplay(&mut self) {
        self.gameplay = InputState::default();
    }

    pub(crate) fn set_key(&mut self, code: KeyCode, pressed: bool) {
        let action = match code {
            KeyCode::KeyW => Action::Forward,
            KeyCode::KeyS => Action::Backward,
            KeyCode::KeyA => Action::Left,
            KeyCode::KeyD => Action::Right,
            KeyCode::Space => {
                self.gameplay.set_action(Action::Use, pressed);
                Action::Up
            }
            KeyCode::KeyE => Action::Use,
            KeyCode::KeyN => Action::ToggleNoclip,
            KeyCode::ControlLeft => {
                self.gameplay.set_action(Action::Attack, pressed);
                Action::Down
            }
            _ => return,
        };
        self.gameplay.set_action(action, pressed);
    }
}
