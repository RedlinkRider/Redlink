//! The rows of Options > Keybindings.

use redlink_input::Action;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::Entry;
use crate::bindings::Bindings;

pub(super) const LABEL: &str = "Keybindings";
pub(super) const NOTICE: &str =
    "Enter adds a key or button (max 4). Fifth replaces oldest; Esc cancels.";

/// Keys of the gameplay actions come from the binding table. The other keys
/// repeat what the window, automap and menus handle. The free-flight camera,
/// automap panning, menu hotkeys and what any key or button does are left out.
pub(super) const ROWS: &[Entry] = &[
    Entry::Heading("Player"),
    Entry::Action("Move Forward", Action::Forward),
    Entry::Action("Move Backward", Action::Backward),
    Entry::Action("Strafe Left", Action::Left),
    Entry::Action("Strafe Right", Action::Right),
    Entry::Action("Turn Left", Action::TurnLeft),
    Entry::Action("Turn Right", Action::TurnRight),
    Entry::Action("Run", Action::Run),
    Entry::Action("Hold to Strafe", Action::Strafe),
    Entry::Action("Use", Action::Use),
    Entry::Action("Attack", Action::Attack),
    Entry::Heading(""),
    Entry::Heading("Weapons"),
    Entry::Action("Weapon Slot 1", Action::WeaponSlot(1)),
    Entry::Action("Weapon Slot 2", Action::WeaponSlot(2)),
    Entry::Action("Weapon Slot 3", Action::WeaponSlot(3)),
    Entry::Action("Weapon Slot 4", Action::WeaponSlot(4)),
    Entry::Action("Weapon Slot 5", Action::WeaponSlot(5)),
    Entry::Action("Weapon Slot 6", Action::WeaponSlot(6)),
    Entry::Action("Weapon Slot 7", Action::WeaponSlot(7)),
    Entry::Action("Weapon Slot 8", Action::WeaponSlot(8)),
    Entry::Action("Weapon Slot 9", Action::WeaponSlot(9)),
    Entry::Heading(""),
    Entry::Heading("Shortcuts"),
    Entry::Heading("Mouse"),
    Entry::Mouse("Skip Intermission", "Left Button"),
    Entry::Mouse("Select in Menu", "Left Button"),
    Entry::Mouse("Scroll Options", "Wheel"),
    Entry::Heading(""),
    Entry::Heading("Game"),
    Entry::Keys("Main Menu", &[KeyCode::Escape]),
    Entry::Keys("Quit While Loading", &[KeyCode::Escape]),
    Entry::Keys("Help", &[KeyCode::F1]),
    Entry::Keys("Open Audio", &[KeyCode::F4]),
    Entry::Keys("Toggle Detail", &[KeyCode::F5]),
    Entry::Keys("Quicksave", &[KeyCode::F6]),
    Entry::Keys("End Game", &[KeyCode::F7]),
    Entry::Keys("Toggle Messages", &[KeyCode::F8]),
    Entry::Keys("Quickload", &[KeyCode::F9]),
    Entry::Keys("Quit Game", &[KeyCode::F10]),
    Entry::Keys("Gamma Correction", &[KeyCode::F11]),
    Entry::Keys("Larger View", &[KeyCode::Equal, KeyCode::NumpadAdd]),
    Entry::Keys("Smaller View", &[KeyCode::Minus, KeyCode::NumpadSubtract]),
    Entry::Heading(""),
    Entry::Heading("Automap"),
    Entry::Keys("Open or Close", &[KeyCode::Tab]),
    Entry::Keys("Zoom In", &[KeyCode::Equal, KeyCode::NumpadAdd]),
    Entry::Keys("Zoom Out", &[KeyCode::Minus, KeyCode::NumpadSubtract]),
    Entry::Keys("Whole Map", &[KeyCode::Digit0, KeyCode::Numpad0]),
    Entry::Keys("Follow Mode", &[KeyCode::KeyF]),
    Entry::Keys("Grid", &[KeyCode::KeyG]),
    Entry::Keys("Mark Spot", &[KeyCode::KeyM]),
    Entry::Keys("Clear Marks", &[KeyCode::KeyC]),
    Entry::Heading(""),
    Entry::Heading("Menus"),
    Entry::Keys("Previous Item", &[KeyCode::ArrowUp]),
    Entry::Keys("Next Item", &[KeyCode::ArrowDown]),
    Entry::Keys("Decrease Setting", &[KeyCode::ArrowLeft]),
    Entry::Keys("Increase Setting", &[KeyCode::ArrowRight]),
    Entry::Keys(
        "Select",
        &[KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space],
    ),
    Entry::Keys("Go Back", &[KeyCode::Escape, KeyCode::Backspace]),
    Entry::Heading(""),
    Entry::Heading("Developer"),
    Entry::Keys("Debug Menu", &[KeyCode::F12]),
];

/// What the right column shows for a binding row.
pub(super) fn value(
    entry: Entry,
    bindings: &Bindings,
    capturing: Option<Action>,
) -> String {
    match entry {
        Entry::Action(_, action) if capturing == Some(action) => {
            "Press a key or button".to_owned()
        }
        Entry::Action(_, action) => {
            join(bindings.keys_for(action).map(key_name).chain(
                bindings.mouse_buttons_for(action).map(mouse_button_name),
            ))
        }
        Entry::Keys(_, keys) => join(keys.iter().copied().map(key_name)),
        Entry::Mouse(_, control) => control.to_owned(),
        _ => String::new(),
    }
}

fn join(names: impl Iterator<Item = String>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

fn mouse_button_name(button: MouseButton) -> String {
    format!("{button:?} Mouse")
}

fn key_name(key: KeyCode) -> String {
    let name = match key {
        KeyCode::ArrowUp => "Up Arrow",
        KeyCode::ArrowDown => "Down Arrow",
        KeyCode::ArrowLeft => "Left Arrow",
        KeyCode::ArrowRight => "Right Arrow",
        KeyCode::ShiftLeft => "Left Shift",
        KeyCode::ShiftRight => "Right Shift",
        KeyCode::AltLeft => "Left Alt",
        KeyCode::AltRight => "Right Alt",
        KeyCode::ControlLeft => "Left Ctrl",
        KeyCode::ControlRight => "Right Ctrl",
        KeyCode::Equal => "=",
        KeyCode::Minus => "-",
        KeyCode::NumpadAdd => "Keypad +",
        KeyCode::NumpadSubtract => "Keypad -",
        KeyCode::NumpadEnter => "Keypad Enter",
        KeyCode::Numpad0 => "Keypad 0",
        _ => {
            let name = format!("{key:?}");
            return name
                .strip_prefix("Key")
                .or_else(|| name.strip_prefix("Digit"))
                .unwrap_or(&name)
                .to_owned();
        }
    };
    name.to_owned()
}

/// Every key listed under `heading`.
#[cfg(test)]
pub(crate) fn listed_keys(heading: &str) -> Vec<KeyCode> {
    let bindings = Bindings::default();
    ROWS.iter()
        .skip_while(|entry| entry.label() != heading)
        .skip(1)
        .take_while(|entry| entry.selectable())
        .flat_map(|entry| match *entry {
            Entry::Action(_, action) => bindings.keys_for(action).collect(),
            Entry::Keys(_, keys) => keys.to_vec(),
            _ => Vec::new(),
        })
        .collect()
}
