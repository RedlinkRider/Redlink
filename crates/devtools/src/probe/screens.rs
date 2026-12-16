//! What runs between and around levels: cheat input.

use std::fmt::Write as _;

use redlink_engine::CheatInput;

/// Typed cheats, with near misses and mixed input.
const CHEATS: [&str; 22] = [
    "iddqd",
    "idkfa",
    "idfa",
    "idclip",
    "idspispopd",
    "idchoppers",
    "idmypos",
    "idbeholdv",
    "idbeholds",
    "idbeholdi",
    "idbeholdr",
    "idbeholda",
    "idbeholdl",
    "idbehold",
    "idclev15",
    "idclev3x",
    "idmus21",
    "iddt",
    "ididdqd",
    "xxidkfa",
    "id dqd",
    "IDDQD",
];

pub(super) fn cheats() -> String {
    let mut text = String::new();
    for typed in CHEATS {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            typed.chars().filter_map(|key| input.push(key)).collect();
        let _ = writeln!(text, "{typed} {actions:?}");
    }
    text
}
