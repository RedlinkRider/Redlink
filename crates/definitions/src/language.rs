//! The original game strings, looked up by their source names.

use std::collections::HashMap;
use std::sync::LazyLock;

type Strings = LazyLock<HashMap<&'static str, String>>;

const FILES: [&str; 7] = [
    include_str!("../language/common.txt"),
    include_str!("../language/doom.txt"),
    include_str!("../language/doom2.txt"),
    include_str!("../language/tnt.txt"),
    include_str!("../language/plutonia.txt"),
    include_str!("../language/boom.txt"),
    include_str!("../language/id24.txt"),
];
static COMMON: Strings = LazyLock::new(|| {
    [FILES[0], FILES[5], FILES[6]].into_iter().flat_map(entries).collect()
});
static DOOM: Strings = LazyLock::new(|| entries(FILES[1]).collect());
static DOOM_II: Strings = LazyLock::new(|| entries(FILES[2]).collect());
static TNT: Strings = LazyLock::new(|| entries(FILES[3]).collect());
static PLUTONIA: Strings = LazyLock::new(|| entries(FILES[4]).collect());

/// Which game an IWAD holds, which picks its own strings before the common
/// ones. Source: `gamemission`.
///
/// ```
/// use redlink_definitions::{GameMission, MapNamingScheme, common_string};
///
/// let mission = GameMission::for_scheme(MapNamingScheme::Numbered);
/// assert_eq!(mission, GameMission::DoomII);
/// assert!(mission.string("HUSTR_1").is_some());
///
/// // A name the game lacks falls back to the strings every game shares.
/// assert_eq!(mission.string("GOTARMOR"), common_string("GOTARMOR"));
/// assert_eq!(mission.string("NO_SUCH_NAME"), None);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameMission {
    /// Doom, The Ultimate Doom and Freedoom Phase 1.
    Doom,
    /// Doom II and Freedoom Phase 2.
    DoomII,
    /// TNT, which keeps Doom II's quit messages and cast.
    Tnt,
    /// Plutonia, which keeps Doom II's quit messages and cast.
    Plutonia,
}

impl GameMission {
    /// Doom's or Doom II's strings, for a game known only by its map naming.
    /// See the [example](Self).
    #[must_use]
    pub const fn for_scheme(scheme: crate::MapNamingScheme) -> Self {
        match scheme {
            crate::MapNamingScheme::Episodes => Self::Doom,
            crate::MapNamingScheme::Numbered => Self::DoomII,
        }
    }

    /// The original string with this source name, such as `E1TEXT`, from this
    /// game's files or the common one. See the [example](Self).
    #[must_use]
    pub fn string(self, name: &str) -> Option<&'static str> {
        let own: &[&Strings] = match self {
            Self::Doom => &[&DOOM],
            Self::DoomII => &[&DOOM_II],
            Self::Tnt => &[&TNT, &DOOM_II],
            Self::Plutonia => &[&PLUTONIA, &DOOM_II],
        };
        own.iter()
            .find_map(|file| file.get(name))
            .or_else(|| COMMON.get(name))
            .map(String::as_str)
    }
}

/// The original string every game shares with this source name, such as
/// `GOTARMOR`. See the [example](GameMission).
#[must_use]
pub fn common_string(name: &str) -> Option<&'static str> {
    COMMON.get(name).map(String::as_str)
}

/// Whether any game of the original has a string with this source name.
///
/// ```
/// use redlink_definitions::is_string_name;
///
/// assert!(is_string_name("GOTARMOR") && is_string_name("HUSTR_1"));
/// assert!(!is_string_name("GOTPIZZA"));
/// ```
#[must_use]
pub fn is_string_name(name: &str) -> bool {
    [&COMMON, &DOOM, &DOOM_II, &TNT, &PLUTONIA]
        .iter()
        .any(|file| file.contains_key(name))
}

/// The source names of every string of the original that reads `text`, in any
/// game. The case of letters does not matter.
pub(crate) fn names_of(text: &str) -> impl Iterator<Item = &'static str> {
    [&COMMON, &DOOM, &DOOM_II, &TNT, &PLUTONIA]
        .into_iter()
        .flat_map(|file| file.iter())
        .filter(move |(_, value)| value.eq_ignore_ascii_case(text))
        .map(|(&name, _)| name)
}

fn entries(source: &str) -> impl Iterator<Item = (&str, String)> {
    source.lines().filter_map(|line| {
        let (name, value) = line.split_once(" = ")?;
        let value = value.strip_suffix(';')?;
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        Some((name, unescape(value)))
    })
}

fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => text.push('\n'),
            Some(other) => text.push(other),
            None => {}
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{FILES, GameMission, common_string, entries};

    #[test]
    fn every_entry_reads_and_escapes_resolve() {
        for file in FILES {
            let lines = file
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with("//"))
                .count();
            assert_eq!(entries(file).count(), lines);
        }
        assert_eq!(
            GameMission::Tnt.string("THUSTR_1"),
            Some("level 1: system control")
        );
        assert_eq!(
            common_string("NIGHTMARE"),
            Some(
                "are you sure? this skill level\nisn't even remotely \
                 fair.\n\npress y or n."
            )
        );
        assert_eq!(
            common_string("D_CDROM"),
            Some("CD-ROM Version: default.cfg from c:\\doomdata\n")
        );
    }

    #[test]
    fn every_game_has_its_finale_texts_and_quit_messages() {
        let games = [
            (GameMission::Doom, "E", 4, 1),
            (GameMission::DoomII, "C", 6, 8),
            (GameMission::Tnt, "T", 6, 8),
            (GameMission::Plutonia, "P", 6, 8),
        ];
        for (mission, prefix, count, first_quit) in games {
            for number in 1..=count {
                let name = format!("{prefix}{number}TEXT");
                assert!(mission.string(&name).is_some(), "{name}");
            }
            for number in first_quit..first_quit + 7 {
                let name = format!("QUITMSG{number}");
                assert!(mission.string(&name).is_some(), "{name}");
            }
        }
        assert_eq!(GameMission::Plutonia.string("CC_HERO"), Some("OUR HERO"));
        assert_eq!(
            GameMission::DoomII.string("QUITMSG8"),
            Some("you want to quit?\nthen, thou hast lost an eighth!")
        );
    }

    #[test]
    fn a_game_finds_no_other_games_strings() {
        assert_eq!(GameMission::Doom.string("C1TEXT"), None);
        assert_eq!(GameMission::Doom.string("QUITMSG8"), None);
        assert_eq!(GameMission::Doom.string("CC_HERO"), None);
        assert_eq!(GameMission::DoomII.string("HUSTR_E1M1"), None);
        assert_eq!(GameMission::DoomII.string("THUSTR_1"), None);
        assert_eq!(GameMission::Tnt.string("P1TEXT"), None);
        assert_eq!(
            GameMission::Doom.string("GOTARMOR"),
            common_string("GOTARMOR")
        );
    }
}
