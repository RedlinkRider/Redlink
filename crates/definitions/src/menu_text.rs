//! Menu text: independently authored labels used when optional menu artwork
//! is unavailable, and the original prompts.
//!
//! ```
//! use redlink_definitions::{GameMission, menu_text};
//!
//! assert!(menu_text::nightmare_message().contains("skill level"));
//! assert!(menu_text::end_game_message().contains("end the game"));
//! assert!(menu_text::unavailable_episode_message().contains("shareware"));
//!
//! // A quit confirmation and its sound are picked by the menu's tic count.
//! let messages = menu_text::quit_messages(GameMission::Doom);
//! assert_eq!(messages.len(), 8);
//! assert_eq!(menu_text::quit_sounds(GameMission::Doom)[0], "DSPLDETH");
//! ```

use crate::language::{GameMission, common_string};

/// Labels for the six entries in the classic main menu, in display order.
pub const MAIN_ITEM_LABELS: [&str; 6] =
    ["Start Game", "Settings", "Load Game", "Save Game", "Help", "Exit"];

/// The selectable classic Options rows.
pub const OPTION_ITEM_LABELS: [&str; 6] =
    ["End Game", "Messages", "Detail", "Screen Size", "Mouse Speed", "Sound"];

/// The Nightmare confirmation. Source: `NIGHTMARE`. See the [example](self).
#[must_use]
pub fn nightmare_message() -> &'static str {
    common_string("NIGHTMARE").unwrap_or_default()
}

/// The End Game confirmation. Source: `ENDGAME`. See the [example](self).
#[must_use]
pub fn end_game_message() -> &'static str {
    common_string("ENDGAME").unwrap_or_default()
}

/// The shareware refusal of a later episode. Source: `SWSTRING`.
/// See the [example](self).
#[must_use]
pub fn unavailable_episode_message() -> &'static str {
    common_string("SWSTRING").unwrap_or_default()
}

/// The quit confirmations a game picks from, each with its prompt. Doom and
/// Doom II each pair the shared line with seven of their own. Source:
/// `QUITMSG`, `endmsg`, `M_QuitDOOM`. See the [example](self).
#[must_use]
pub fn quit_messages(mission: GameMission) -> Vec<String> {
    let prompt = common_string("DOSY").unwrap_or_default();
    std::iter::once("QUITMSG".to_owned())
        .chain((1..=14).map(|number| format!("QUITMSG{number}")))
        .filter_map(|name| mission.string(&name))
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
    use crate::{GameMission, LumpName};

    #[test]
    fn each_game_picks_from_eight_quit_messages() {
        let doom = quit_messages(GameMission::Doom);
        let doom_ii = quit_messages(GameMission::DoomII);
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
