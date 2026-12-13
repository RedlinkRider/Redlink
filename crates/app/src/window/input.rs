//! Physical gameplay bindings and window capture state.

use redlink_input::{Action, InputState};
use winit::event::MouseButton;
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
        for &(key, actions) in DEFAULT_BINDINGS {
            if key == code {
                for &action in actions {
                    self.gameplay.set_action(action, pressed);
                }
            }
        }
    }

    /// Sets the actions bound to `button`. A press counts only while the
    /// mouse is captured, so the click that captures it does nothing else.
    pub(crate) fn set_mouse_button(
        &mut self,
        button: MouseButton,
        pressed: bool,
    ) {
        if pressed && !self.mouse_captured {
            return;
        }
        for &(bound, action) in DEFAULT_MOUSE_BINDINGS {
            if bound == button {
                self.gameplay.set_action(action, pressed);
            }
        }
    }
}

/// The default key for each gameplay action, the one place to change when
/// rebinding arrives.
pub(crate) const DEFAULT_BINDINGS: &[(KeyCode, &[Action])] = &[
    (KeyCode::KeyW, &[Action::Forward]),
    (KeyCode::ArrowUp, &[Action::Forward]),
    (KeyCode::KeyS, &[Action::Backward]),
    (KeyCode::ArrowDown, &[Action::Backward]),
    (KeyCode::KeyA, &[Action::Left]),
    (KeyCode::KeyD, &[Action::Right]),
    (KeyCode::ArrowLeft, &[Action::TurnLeft]),
    (KeyCode::ArrowRight, &[Action::TurnRight]),
    (KeyCode::ShiftLeft, &[Action::Run]),
    (KeyCode::ShiftRight, &[Action::Run]),
    (KeyCode::AltLeft, &[Action::Strafe]),
    (KeyCode::AltRight, &[Action::Strafe]),
    (KeyCode::Space, &[Action::Use, Action::Up]),
    (KeyCode::KeyE, &[Action::Use]),
    (KeyCode::KeyN, &[Action::ToggleNoclip]),
    (KeyCode::Digit1, &[Action::WeaponSlot(1)]),
    (KeyCode::Digit2, &[Action::WeaponSlot(2)]),
    (KeyCode::Digit3, &[Action::WeaponSlot(3)]),
    (KeyCode::Digit4, &[Action::WeaponSlot(4)]),
    (KeyCode::Digit5, &[Action::WeaponSlot(5)]),
    (KeyCode::Digit6, &[Action::WeaponSlot(6)]),
    (KeyCode::Digit7, &[Action::WeaponSlot(7)]),
    (KeyCode::ControlLeft, &[Action::Attack, Action::Down]),
];

/// The default mouse button for each gameplay action.
const DEFAULT_MOUSE_BINDINGS: &[(MouseButton, Action)] =
    &[(MouseButton::Left, Action::Attack)];

/// The mouse buttons bound to `action`.
pub(crate) fn bound_mouse_buttons(
    action: Action,
) -> impl Iterator<Item = MouseButton> {
    DEFAULT_MOUSE_BINDINGS
        .iter()
        .filter(move |(_, bound)| *bound == action)
        .map(|&(button, _)| button)
}

/// The keys bound to `action`, in the order of the binding table.
pub(crate) fn bound_keys(action: Action) -> impl Iterator<Item = KeyCode> {
    DEFAULT_BINDINGS
        .iter()
        .filter(move |(_, actions)| actions.contains(&action))
        .map(|&(key, _)| key)
}

pub(super) fn cheat_character(code: KeyCode) -> Option<char> {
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
