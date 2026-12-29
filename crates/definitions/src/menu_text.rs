//! Menu text: independently authored labels used when optional menu artwork
//! is unavailable, and the original prompts.
//!
//! ```
//! use redlink_definitions::{GameDefinitions, GameMission, menu_text};
//!
//! let game = GameDefinitions::builtin();
//! assert!(menu_text::nightmare_message(game).contains("skill level"));
//! assert!(menu_text::end_game_message(game).contains("end the game"));
//! assert!(menu_text::unavailable_episode_message(game).contains("shareware"));
//!
//! // A quit confirmation and its sound are picked by the menu's tic count.
//! let messages = menu_text::quit_messages(game, GameMission::Doom);
//! assert_eq!(messages.len(), 8);
//! assert_eq!(menu_text::quit_sounds(GameMission::Doom)[0], "DSPLDETH");
//! ```

use crate::GameDefinitions;
use crate::language::GameMission;

/// Labels for the six entries in the classic main menu, in display order.
pub const MAIN_ITEM_LABELS: [&str; 6] =
    ["Start Game", "Settings", "Load Game", "Save Game", "Help", "Exit"];

/// The names of Doom's episodes, which the original only has as pictures. They
/// stand in when a WAD adds an episode without a picture.
pub const EPISODE_NAMES: [&str; 4] = [
    "Knee-Deep in the Dead",
    "The Shores of Hell",
    "Inferno",
    "Thy Flesh Consumed",
];

/// The selectable classic Options rows.
pub const OPTION_ITEM_LABELS: [&str; 6] =
    ["End Game", "Messages", "Detail", "Screen Size", "Mouse Speed", "Sound"];

/// The Nightmare confirmation. Source: `NIGHTMARE`. See the [example](self).
#[must_use]
pub fn nightmare_message(game: &GameDefinitions) -> &str {
    game.common_string("NIGHTMARE").unwrap_or_default()
}

/// The End Game confirmation. Source: `ENDGAME`. See the [example](self).
#[must_use]
pub fn end_game_message(game: &GameDefinitions) -> &str {
    game.common_string("ENDGAME").unwrap_or_default()
}

/// The quicksave question: whether to save, or to save over the quicksave
/// `replaced` describes. Source: `QSPROMPT`.
///
/// ```
/// use redlink_definitions::{GameDefinitions, menu_text};
///
/// let game = GameDefinitions::builtin();
/// assert!(menu_text::quicksave_message(game, None).starts_with("quicksave your game?"));
/// assert!(menu_text::quicksave_message(game, Some("MAP07")).contains("'MAP07'"));
/// assert!(menu_text::quickload_message(game, "MAP07").contains("'MAP07'"));
/// let changed = menu_text::changed_map_message(&["DOOM2.WAD".to_owned()]);
/// assert!(changed.contains("DOOM2.WAD") && changed.contains("are you sure?"));
/// assert!(menu_text::no_quicksave_message().ends_with("press a key."));
/// assert!(menu_text::save_error_message("disk full").contains("disk full"));
/// ```
#[must_use]
pub fn quicksave_message(
    game: &GameDefinitions,
    replaced: Option<&str>,
) -> String {
    match replaced {
        Some(name) => {
            let prompt = game.common_string("QSPROMPT").unwrap_or_default();
            prompt.replace("%s", name)
        }
        None => "quicksave your game?\n\npress y or n.".to_owned(),
    }
}

/// The question whether to load the quicksave `name` describes. Source:
/// `QLPROMPT`. See the [example](quicksave_message).
#[must_use]
pub fn quickload_message(game: &GameDefinitions, name: &str) -> String {
    game.common_string("QLPROMPT").unwrap_or_default().replace("%s", name)
}

/// The question whether to load a game saved on another version of its map,
/// with the WADs it was saved with. See the [example](quicksave_message).
#[must_use]
pub fn changed_map_message(wads: &[String]) -> String {
    let wads = wads.join("\n");
    format!(
        "this game was saved on a different\nversion of the map, with\n\n\
         {wads}\n\nare you sure?\n\npress y or n."
    )
}

/// What quickload says without a quicksave. The original asks to pick a slot
/// first (`QSAVESPOT`), which Redlink does itself.
/// See the [example](quicksave_message).
#[must_use]
pub const fn no_quicksave_message() -> &'static str {
    "there is no quicksave yet!\n\npress a key."
}

/// Says that a game could not be saved or loaded, and why.
/// See the [example](quicksave_message).
#[must_use]
pub fn save_error_message(reason: &str) -> String {
    format!("{reason}\n\npress a key.")
}

/// The shareware refusal of a later episode. Source: `SWSTRING`.
/// See the [example](self).
#[must_use]
pub fn unavailable_episode_message(game: &GameDefinitions) -> &str {
    game.common_string("SWSTRING").unwrap_or_default()
}

/// The quit confirmations a game picks from, each with its prompt. Doom and
/// Doom II each pair the shared line with seven of their own. Source:
/// `QUITMSG`, `endmsg`, `M_QuitDOOM`. See the [example](self).
#[must_use]
pub fn quit_messages(
    game: &GameDefinitions,
    mission: GameMission,
) -> Vec<String> {
    let prompt = game.common_string("DOSY").unwrap_or_default();
    std::iter::once("QUITMSG".to_owned())
        .chain((1..=14).map(|number| format!("QUITMSG{number}")))
        .filter_map(|name| game.string(mission, &name))
        .map(|message| format!("{message}\n\n{prompt}"))
        .collect()
}

/// The sounds a quit plays, one of the eight picked by the menu's tic count.
/// Doom and Doom II each keep their own list; TNT and Plutonia keep Doom II's.
/// Source: `quitsounds`, `quitsounds2`. See the [example](self).
#[must_use]
pub const fn quit_sounds(mission: GameMission) -> [&'static str; 8] {
    match mission {
        GameMission::Doom => [
            "DSPLDETH", "DSDMPAIN", "DSPOPAIN", "DSSLOP", "DSTELEPT",
            "DSPOSIT1", "DSPOSIT3", "DSSGTATK",
        ],
        GameMission::DoomII | GameMission::Tnt | GameMission::Plutonia => [
            "DSVILACT", "DSGETPOW", "DSBOSCUB", "DSSLOP", "DSSKESWG",
            "DSKNTDTH", "DSBSPACT", "DSSGTATK",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::{quit_messages, quit_sounds};
    use crate::{GameDefinitions, GameMission, LumpName};

    #[test]
    fn each_game_picks_from_eight_quit_messages() {
        let game = GameDefinitions::builtin();
        let doom = quit_messages(game, GameMission::Doom);
        let doom_ii = quit_messages(game, GameMission::DoomII);
        assert_eq!((doom.len(), doom_ii.len()), (8, 8));
        assert_eq!(doom[0], doom_ii[0]);
        assert!(doom[7].starts_with("go ahead and leave."));
        assert!(doom_ii[1].starts_with("you want to quit?"));
        assert!(doom_ii[7].ends_with("\n\n(press y to quit)"));
    }

    #[test]
    fn quit_sound_lists_hold_eight_valid_digital_lumps() {
        for mission in [GameMission::Doom, GameMission::DoomII] {
            let lumps = quit_sounds(mission);
            assert_eq!(lumps.len(), 8);
            for lump in lumps {
                assert!(lump.starts_with("DS"), "{lump}");
                assert!(LumpName::parse(lump).is_ok(), "{lump}");
            }
        }
        assert_eq!(quit_sounds(GameMission::Doom)[0], "DSPLDETH");
        assert_eq!(
            quit_sounds(GameMission::Tnt),
            quit_sounds(GameMission::DoomII)
        );
    }
}
