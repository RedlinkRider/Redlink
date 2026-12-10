//! The original game strings, looked up by their source names.

use std::collections::HashMap;
use std::sync::LazyLock;

const COMMON: &str = include_str!("../language/common.txt");
const FILES: [&str; 5] = [
    COMMON,
    include_str!("../language/doom.txt"),
    include_str!("../language/doom2.txt"),
    include_str!("../language/tnt.txt"),
    include_str!("../language/plutonia.txt"),
];

static STRINGS: LazyLock<HashMap<&'static str, String>> =
    LazyLock::new(|| FILES.into_iter().flat_map(entries).collect());

/// The original string with this source name, such as `GOTARMOR`.
#[must_use]
pub fn original_string(name: &str) -> Option<&'static str> {
    STRINGS.get(name).map(String::as_str)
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
    use super::{FILES, entries, original_string};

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
            original_string("THUSTR_1"),
            Some("level 1: system control")
        );
        assert_eq!(
            original_string("NIGHTMARE"),
            Some(
                "are you sure? this skill level\nisn't even remotely \
                 fair.\n\npress y or n."
            )
        );
        assert_eq!(
            original_string("D_CDROM"),
            Some("CD-ROM Version: default.cfg from c:\\doomdata\n")
        );
    }

    #[test]
    fn every_game_has_its_finale_texts_and_quit_messages() {
        for prefix in ["E", "C", "T", "P"] {
            let count = if prefix == "E" { 4 } else { 6 };
            for number in 1..=count {
                let name = format!("{prefix}{number}TEXT");
                assert!(original_string(&name).is_some(), "{name}");
            }
        }
        for number in 1..=14 {
            let name = format!("QUITMSG{number}");
            assert!(original_string(&name).is_some(), "{name}");
        }
        assert_eq!(original_string("CC_HERO"), Some("OUR HERO"));
        assert_eq!(
            original_string("QUITMSG8"),
            Some("you want to quit?\nthen, thou hast lost an eighth!")
        );
    }
}
