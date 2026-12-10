//! The original game strings, looked up by their source names.

use std::collections::HashMap;
use std::sync::LazyLock;

type Strings = LazyLock<HashMap<&'static str, String>>;

const FILES: [&str; 5] = [
    include_str!("../language/common.txt"),
    include_str!("../language/doom.txt"),
    include_str!("../language/doom2.txt"),
    include_str!("../language/tnt.txt"),
    include_str!("../language/plutonia.txt"),
];
static COMMON: Strings = LazyLock::new(|| entries(FILES[0]).collect());
static DOOM: Strings = LazyLock::new(|| entries(FILES[1]).collect());
static DOOM_II: Strings = LazyLock::new(|| entries(FILES[2]).collect());
static TNT: Strings = LazyLock::new(|| entries(FILES[3]).collect());
static PLUTONIA: Strings = LazyLock::new(|| entries(FILES[4]).collect());

/// The strings one game looks up: its own files, then the common one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    /// Doom, The Ultimate Doom and Freedoom Phase 1.
    Doom,
    /// Doom II and Freedoom Phase 2.
    DoomII,
    /// TNT, which keeps Doom II's quit messages and cast.
    Tnt,
    /// Plutonia, which keeps Doom II's quit messages and cast.
    Plutonia,
}

impl Language {
    /// Doom's or Doom II's strings, for a game known only by its map
    /// naming.
    #[must_use]
    pub const fn for_scheme(scheme: crate::MapNamingScheme) -> Self {
        match scheme {
            crate::MapNamingScheme::Episodes => Self::Doom,
            crate::MapNamingScheme::Numbered => Self::DoomII,
        }
    }

    /// The original string with this source name, such as `E1TEXT`, from
    /// this game's files or the common one.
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
/// `GOTARMOR`.
#[must_use]
pub fn common_string(name: &str) -> Option<&'static str> {
    COMMON.get(name).map(String::as_str)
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
    use super::{FILES, Language, common_string, entries};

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
            Language::Tnt.string("THUSTR_1"),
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
            (Language::Doom, "E", 4, 1),
            (Language::DoomII, "C", 6, 8),
            (Language::Tnt, "T", 6, 8),
            (Language::Plutonia, "P", 6, 8),
        ];
        for (language, prefix, count, first_quit) in games {
            for number in 1..=count {
                let name = format!("{prefix}{number}TEXT");
                assert!(language.string(&name).is_some(), "{name}");
            }
            for number in first_quit..first_quit + 7 {
                let name = format!("QUITMSG{number}");
                assert!(language.string(&name).is_some(), "{name}");
            }
        }
        assert_eq!(Language::Plutonia.string("CC_HERO"), Some("OUR HERO"));
        assert_eq!(
            Language::DoomII.string("QUITMSG8"),
            Some("you want to quit?\nthen, thou hast lost an eighth!")
        );
    }

    #[test]
    fn a_game_finds_no_other_games_strings() {
        assert_eq!(Language::Doom.string("C1TEXT"), None);
        assert_eq!(Language::Doom.string("QUITMSG8"), None);
        assert_eq!(Language::Doom.string("CC_HERO"), None);
        assert_eq!(Language::DoomII.string("HUSTR_E1M1"), None);
        assert_eq!(Language::DoomII.string("THUSTR_1"), None);
        assert_eq!(Language::Tnt.string("P1TEXT"), None);
        assert_eq!(
            Language::Doom.string("GOTARMOR"),
            common_string("GOTARMOR")
        );
    }
}
