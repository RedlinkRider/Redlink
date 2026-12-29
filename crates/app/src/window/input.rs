//! Physical gameplay bindings and window capture state.

use redlink_input::{Action, InputState};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::bindings::Bindings;
#[cfg(test)]
pub(crate) use crate::bindings::DEFAULT_BINDINGS;

#[derive(Debug, Default)]
pub(crate) struct WindowInput {
    pub(crate) gameplay: InputState,
    pub(crate) bindings: Bindings,
    pub(crate) mouse_captured: bool,
    /// Focus loss dropped a capture that should resume on focus gain.
    pub(crate) resume_capture: bool,
    pub(super) held_keys: Vec<KeyCode>,
    pub(super) held_buttons: Vec<MouseButton>,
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
        self.held_keys.clear();
        self.held_buttons.clear();
    }

    pub(crate) fn set_key(&mut self, code: KeyCode, pressed: bool) {
        track_input(&mut self.held_keys, code, pressed);
        for action in self.bindings.actions_for_key(code) {
            self.gameplay
                .set_action(action, pressed || self.action_is_held(action));
        }
    }

    /// Sets the actions bound to `button`. A press counts only while the
    /// mouse is captured, so the click that captures it does nothing else.
    pub(crate) fn set_mouse_button(
        &mut self,
        button: MouseButton,
        pressed: bool,
        require_capture: bool,
    ) {
        if pressed && require_capture && !self.mouse_captured {
            return;
        }
        track_input(&mut self.held_buttons, button, pressed);
        for action in self.bindings.actions_for_mouse_button(button) {
            self.gameplay
                .set_action(action, pressed || self.action_is_held(action));
        }
        self.gameplay.set_mouse_movement(
            self.mouse_holds(Action::Forward),
            self.mouse_holds(Action::Strafe),
        );
    }

    fn action_is_held(&self, action: Action) -> bool {
        self.bindings.keys_for(action).any(|key| self.held_keys.contains(&key))
            || self.mouse_holds(action)
    }

    /// Whether a held mouse button is bound to `action`.
    fn mouse_holds(&self, action: Action) -> bool {
        self.bindings
            .mouse_buttons_for(action)
            .any(|button| self.held_buttons.contains(&button))
    }
}

fn track_input<T: Copy + PartialEq>(
    held: &mut Vec<T>,
    input: T,
    pressed: bool,
) {
    if pressed {
        if !held.contains(&input) {
            held.push(input);
        }
    } else {
        held.retain(|&item| item != input);
    }
}

/// The letter or digit of a key, for cheats and menus.
pub(crate) fn typed_character(code: KeyCode) -> Option<char> {
    let character = match code {
        KeyCode::KeyA => 'a',
        KeyCode::KeyB => 'b',
        KeyCode::KeyC => 'c',
        KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyG => 'g',
        KeyCode::KeyH => 'h',
        KeyCode::KeyI => 'i',
        KeyCode::KeyJ => 'j',
        KeyCode::KeyK => 'k',
        KeyCode::KeyL => 'l',
        KeyCode::KeyM => 'm',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
        KeyCode::KeyP => 'p',
        KeyCode::KeyQ => 'q',
        KeyCode::KeyR => 'r',
        KeyCode::KeyS => 's',
        KeyCode::KeyT => 't',
        KeyCode::KeyU => 'u',
        KeyCode::KeyV => 'v',
        KeyCode::KeyW => 'w',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        KeyCode::Digit0 | KeyCode::Numpad0 => '0',
        KeyCode::Digit1 | KeyCode::Numpad1 => '1',
        KeyCode::Digit2 | KeyCode::Numpad2 => '2',
        KeyCode::Digit3 | KeyCode::Numpad3 => '3',
        KeyCode::Digit4 | KeyCode::Numpad4 => '4',
        KeyCode::Digit5 | KeyCode::Numpad5 => '5',
        KeyCode::Digit6 | KeyCode::Numpad6 => '6',
        KeyCode::Digit7 | KeyCode::Numpad7 => '7',
        KeyCode::Digit8 | KeyCode::Numpad8 => '8',
        KeyCode::Digit9 | KeyCode::Numpad9 => '9',
        _ => return None,
    };
    Some(character)
}
