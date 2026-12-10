//! Menu text: independently authored labels used when optional menu artwork
//! is unavailable, and the original prompts.

use crate::MapNamingScheme;
use crate::language::original_string;

pub const MAIN_ITEM_LABELS: [&str; 6] =
    ["Start Game", "Settings", "Load Game", "Save Game", "Help", "Exit"];

/// The Options rows; the empty rows hold the sliders.
pub const OPTION_ITEM_LABELS: [&str; 8] = [
    "End Game",
    "Messages",
    "Detail",
    "Screen Size",
    "",
    "Mouse Speed",
    "",
    "Sound",
];

/// The Nightmare confirmation. Source: `NIGHTMARE`.
#[must_use]
pub fn nightmare_message() -> &'static str {
    original_string("NIGHTMARE").unwrap_or_default()
}

/// The End Game confirmation. Source: `ENDGAME`.
#[must_use]
pub fn end_game_message() -> &'static str {
    original_string("ENDGAME").unwrap_or_default()
}

/// The shareware refusal of a later episode. Source: `SWSTRING`.
#[must_use]
pub fn unavailable_episode_message() -> &'static str {
    original_string("SWSTRING").unwrap_or_default()
}

/// The quit confirmations a game picks from, each with its prompt. Doom and
/// Doom II each pair the shared line with seven of their own. Source:
/// `QUITMSG`, `endmsg`, `M_QuitDOOM`.
#[must_use]
pub fn quit_messages(scheme: MapNamingScheme) -> Vec<String> {
    let first = match scheme {
        MapNamingScheme::Episodes => 1,
        MapNamingScheme::Numbered => 8,
    };
    let prompt = original_string("DOSY").unwrap_or_default();
    std::iter::once("QUITMSG".to_owned())
        .chain((first..first + 7).map(|number| format!("QUITMSG{number}")))
        .filter_map(|name| original_string(&name))
        .map(|message| format!("{message}\n\n{prompt}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{MapNamingScheme, quit_messages};

    #[test]
    fn each_game_picks_from_eight_quit_messages() {
        let doom = quit_messages(MapNamingScheme::Episodes);
        let doom_ii = quit_messages(MapNamingScheme::Numbered);
        assert_eq!((doom.len(), doom_ii.len()), (8, 8));
        assert_eq!(doom[0], doom_ii[0]);
        assert!(doom[7].starts_with("go ahead and leave."));
        assert!(doom_ii[1].starts_with("you want to quit?"));
        assert!(doom_ii[7].ends_with("\n\n(press y to quit)"));
    }
}
