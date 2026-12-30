//! Configurable physical bindings for gameplay actions.

use redlink_input::Action;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

const MAX_BINDINGS_PER_ACTION: usize = 4;

const CONFIGURABLE_ACTIONS: &[(&str, Action)] = &[
    ("forward", Action::Forward),
    ("backward", Action::Backward),
    ("strafe_left", Action::Left),
    ("strafe_right", Action::Right),
    ("turn_left", Action::TurnLeft),
    ("turn_right", Action::TurnRight),
    ("run", Action::Run),
    ("strafe", Action::Strafe),
    ("use", Action::Use),
    ("attack", Action::Attack),
    ("weapon_1", Action::WeaponSlot(1)),
    ("weapon_2", Action::WeaponSlot(2)),
    ("weapon_3", Action::WeaponSlot(3)),
    ("weapon_4", Action::WeaponSlot(4)),
    ("weapon_5", Action::WeaponSlot(5)),
    ("weapon_6", Action::WeaponSlot(6)),
    ("weapon_7", Action::WeaponSlot(7)),
    ("weapon_8", Action::WeaponSlot(8)),
    ("weapon_9", Action::WeaponSlot(9)),
];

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
    (KeyCode::Digit8, &[Action::WeaponSlot(8)]),
    (KeyCode::Digit9, &[Action::WeaponSlot(9)]),
    (KeyCode::ControlLeft, &[Action::Attack, Action::Down]),
];

const DEFAULT_MOUSE_BINDINGS: &[(MouseButton, Action)] =
    &[(MouseButton::Left, Action::Attack)];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Bindings {
    keys: Vec<(KeyCode, Action)>,
    mouse_buttons: Vec<(MouseButton, Action)>,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            keys: DEFAULT_BINDINGS
                .iter()
                .flat_map(|(key, actions)| {
                    actions.iter().map(|&action| (*key, action))
                })
                .collect(),
            mouse_buttons: DEFAULT_MOUSE_BINDINGS.to_vec(),
        }
    }
}

impl Bindings {
    pub(crate) fn keys_for(
        &self,
        action: Action,
    ) -> impl Iterator<Item = KeyCode> + '_ {
        self.keys
            .iter()
            .filter(move |(_, bound)| *bound == action)
            .map(|&(key, _)| key)
    }

    pub(crate) fn mouse_buttons_for(
        &self,
        action: Action,
    ) -> impl Iterator<Item = MouseButton> + '_ {
        self.mouse_buttons
            .iter()
            .filter(move |(_, bound)| *bound == action)
            .map(|&(button, _)| button)
    }

    pub(crate) fn actions_for_key(
        &self,
        key: KeyCode,
    ) -> impl Iterator<Item = Action> + '_ {
        self.keys
            .iter()
            .filter(move |(bound, _)| *bound == key)
            .map(|&(_, action)| action)
    }

    pub(crate) fn actions_for_mouse_button(
        &self,
        button: MouseButton,
    ) -> impl Iterator<Item = Action> + '_ {
        self.mouse_buttons
            .iter()
            .filter(move |(bound, _)| *bound == button)
            .map(|&(_, action)| action)
    }

    pub(crate) fn rebind_key(&mut self, action: Action, key: KeyCode) {
        self.keys.retain(|&(bound, owner)| {
            bound != key
                || owner == action
                || !CONFIGURABLE_ACTIONS
                    .iter()
                    .any(|&(_, candidate)| candidate == owner)
        });
        if self.keys.contains(&(key, action)) {
            return;
        }
        if self.keys.iter().filter(|(_, bound)| *bound == action).count()
            == MAX_BINDINGS_PER_ACTION
            && let Some(oldest) =
                self.keys.iter().position(|(_, bound)| *bound == action)
        {
            self.keys.remove(oldest);
        }
        self.keys.push((key, action));
    }

    pub(crate) fn rebind_mouse_button(
        &mut self,
        action: Action,
        button: MouseButton,
    ) {
        self.mouse_buttons
            .retain(|&(bound, owner)| bound != button || owner == action);
        if self.mouse_buttons.contains(&(button, action)) {
            return;
        }
        if self
            .mouse_buttons
            .iter()
            .filter(|(_, bound)| *bound == action)
            .count()
            == MAX_BINDINGS_PER_ACTION
            && let Some(oldest) = self
                .mouse_buttons
                .iter()
                .position(|(_, bound)| *bound == action)
        {
            self.mouse_buttons.remove(oldest);
        }
        self.mouse_buttons.push((button, action));
    }

    pub(crate) fn key_value(&self, action: Action) -> String {
        let value = self
            .keys_for(action)
            .map(|key| format!("{key:?}"))
            .collect::<Vec<_>>()
            .join(",");
        if value.is_empty() { "none".to_owned() } else { value }
    }

    pub(crate) fn mouse_value(&self, action: Action) -> String {
        let value = self
            .mouse_buttons_for(action)
            .map(|button| match button {
                MouseButton::Left => "Left".to_owned(),
                MouseButton::Right => "Right".to_owned(),
                MouseButton::Middle => "Middle".to_owned(),
                MouseButton::Back => "Back".to_owned(),
                MouseButton::Forward => "Forward".to_owned(),
                MouseButton::Other(number) => format!("Other({number})"),
            })
            .collect::<Vec<_>>()
            .join(",");
        if value.is_empty() { "none".to_owned() } else { value }
    }

    pub(crate) fn set_config_value(
        &mut self,
        name: &str,
        value: &str,
    ) -> Option<bool> {
        let (kind, action) =
            CONFIGURABLE_ACTIONS.iter().find_map(|(action_name, action)| {
                if name == format!("redlink_bind_{action_name}") {
                    Some((false, *action))
                } else if name == format!("redlink_mouse_{action_name}") {
                    Some((true, *action))
                } else {
                    None
                }
            })?;
        if kind {
            return Some(self.set_mouse_value(action, value));
        }
        Some(self.set_key_value(action, value))
    }

    pub(crate) fn config_text(&self) -> String {
        CONFIGURABLE_ACTIONS
            .iter()
            .flat_map(|(name, action)| {
                [
                    format!(
                        "redlink_bind_{name} {}\n",
                        self.key_value(*action)
                    ),
                    format!(
                        "redlink_mouse_{name} {}\n",
                        self.mouse_value(*action)
                    ),
                ]
            })
            .collect()
    }

    fn set_keys(
        &mut self,
        action: Action,
        keys: impl IntoIterator<Item = KeyCode>,
    ) {
        self.keys.retain(|(_, bound)| *bound != action);
        self.keys.extend(keys.into_iter().map(|key| (key, action)));
    }

    fn set_key_value(&mut self, action: Action, value: &str) -> bool {
        if value == "none" {
            self.set_keys(action, []);
            return true;
        }
        let mut keys = Vec::new();
        for value in value.split(',') {
            let Some(key) = parse_key(value) else { return false };
            if is_reserved_key(key) || keys.contains(&key) {
                return false;
            }
            keys.push(key);
            if keys.len() > MAX_BINDINGS_PER_ACTION {
                return false;
            }
        }
        if keys.is_empty() {
            return false;
        }
        self.set_keys(action, keys);
        true
    }

    fn set_mouse_value(&mut self, action: Action, value: &str) -> bool {
        if value == "none" {
            self.mouse_buttons.retain(|(_, bound)| *bound != action);
            return true;
        }
        let mut buttons = Vec::new();
        for value in value.split(',') {
            let Some(button) = parse_mouse_button(value) else {
                return false;
            };
            if buttons.contains(&button) {
                return false;
            }
            buttons.push(button);
            if buttons.len() > MAX_BINDINGS_PER_ACTION {
                return false;
            }
        }
        self.mouse_buttons.retain(|(_, bound)| *bound != action);
        self.mouse_buttons
            .extend(buttons.into_iter().map(|button| (button, action)));
        true
    }
}

fn parse_key(name: &str) -> Option<KeyCode> {
    KEY_CODES.iter().copied().find(|key| format!("{key:?}") == name)
}

fn parse_mouse_button(name: &str) -> Option<MouseButton> {
    Some(match name {
        "Left" => MouseButton::Left,
        "Right" => MouseButton::Right,
        "Middle" => MouseButton::Middle,
        "Back" => MouseButton::Back,
        "Forward" => MouseButton::Forward,
        _ => {
            let number = name.strip_prefix("Other(")?.strip_suffix(')')?;
            MouseButton::Other(number.parse().ok()?)
        }
    })
}

pub(crate) fn can_bind_key(key: KeyCode) -> bool {
    KEY_CODES.contains(&key) && !is_reserved_key(key)
}

fn is_reserved_key(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::Escape
            | KeyCode::F1
            | KeyCode::F5
            | KeyCode::F7
            | KeyCode::F8
            | KeyCode::F10
            | KeyCode::F11
            | KeyCode::F12
            | KeyCode::Tab
            | KeyCode::Equal
            | KeyCode::NumpadAdd
            | KeyCode::Minus
            | KeyCode::NumpadSubtract
    )
}

const KEY_CODES: &[KeyCode] = &[
    KeyCode::Backquote,
    KeyCode::Backslash,
    KeyCode::BracketLeft,
    KeyCode::BracketRight,
    KeyCode::Comma,
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Equal,
    KeyCode::IntlBackslash,
    KeyCode::IntlRo,
    KeyCode::IntlYen,
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
    KeyCode::Minus,
    KeyCode::Period,
    KeyCode::Quote,
    KeyCode::Semicolon,
    KeyCode::Slash,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::Backspace,
    KeyCode::CapsLock,
    KeyCode::ContextMenu,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::Enter,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::Space,
    KeyCode::Delete,
    KeyCode::End,
    KeyCode::Home,
    KeyCode::Insert,
    KeyCode::PageDown,
    KeyCode::PageUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::ArrowUp,
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadDecimal,
    KeyCode::NumpadDivide,
    KeyCode::NumpadEnter,
    KeyCode::NumpadEqual,
    KeyCode::NumpadMultiply,
    KeyCode::NumpadSubtract,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F6,
    KeyCode::F9,
    KeyCode::F13,
    KeyCode::F14,
    KeyCode::F15,
    KeyCode::F16,
    KeyCode::F17,
    KeyCode::F18,
    KeyCode::F19,
    KeyCode::F20,
    KeyCode::F21,
    KeyCode::F22,
    KeyCode::F23,
    KeyCode::F24,
];
