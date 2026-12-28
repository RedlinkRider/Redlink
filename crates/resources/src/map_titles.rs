//! Resolution of text titles for mounted maps.

use std::iter::Peekable;
use std::str::Chars;

use redlink_definitions::{GameMission, classic_map_title};

use crate::{LumpName, Namespace, ResourceStore};

impl ResourceStore {
    /// Resolves a map title from mounted metadata or the classic title table.
    /// Returns `None` if the caller should display the map marker alone.
    /// See the [example](Self::mount_game).
    #[must_use]
    pub fn map_title(&self, marker: &str) -> Option<String> {
        let source = lump_text(self, "MAPINFO")
            .and_then(|mapinfo| mapinfo_title_source(mapinfo, marker))
            .unwrap_or_default();
        if source.title.is_some() {
            return source.title;
        }
        let profile = self.base_iwad_profile();
        let prefix =
            profile.map_or("HUSTR_", |profile| profile.map_title_prefix);
        let game = profile.map_or_else(
            || {
                if marker.to_ascii_uppercase().starts_with("MAP") {
                    GameMission::DoomII
                } else {
                    GameMission::Doom
                }
            },
            |profile| profile.mission,
        );
        let default_key = default_map_title_key(marker, prefix);
        let key = source.lookup_key.as_deref().or(default_key.as_deref())?;
        let language = lump_text(self, "LANGUAGE");
        language
            .and_then(|source| language_value(source, key))
            .or_else(|| lump_text(self, key).map(str::to_owned))
            .or_else(|| {
                default_key
                    .as_deref()
                    .and_then(|key| {
                        classic_map_title(self.game_definitions(), game, key)
                    })
                    .map(str::to_owned)
            })
    }
}

fn lump_text<'a>(resources: &'a ResourceStore, name: &str) -> Option<&'a str> {
    let name = LumpName::parse(name).ok()?;
    let id = resources.find(Namespace::Global, name)?;
    let bytes = resources.bytes(id).ok()?;
    std::str::from_utf8(bytes).ok()
}

fn default_map_title_key(marker: &str, prefix: &str) -> Option<String> {
    let marker = marker.to_ascii_uppercase();
    let bytes = marker.as_bytes();
    if bytes.len() == 4
        && bytes.first() == Some(&b'E')
        && bytes.get(2) == Some(&b'M')
    {
        Some(format!("HUSTR_{marker}"))
    } else if let Some(number) = marker.strip_prefix("MAP") {
        let number = number.parse::<u32>().ok()?;
        Some(format!("{prefix}{number}"))
    } else {
        None
    }
}

/// What a `MAPINFO` map entry says about its title.
#[derive(Default)]
struct TitleSource {
    title: Option<String>,
    /// Name of the `LANGUAGE` text holding the title.
    lookup_key: Option<String>,
}

/// Reads the last entry for this map. A `name` inside its block wins over the
/// title in its header, but a header `lookup` wins over one in the block.
fn mapinfo_title_source(source: &str, marker: &str) -> Option<TitleSource> {
    let tokens = mapinfo_tokens(source);
    let (header, block) = map_entry(&tokens, marker)?;
    let mut found = match header {
        [keyword, rest @ ..] if keyword.eq_ignore_ascii_case("lookup") => {
            TitleSource { title: None, lookup_key: rest.first().cloned() }
        }
        _ => TitleSource { title: header.first().cloned(), lookup_key: None },
    };
    for pair in block.windows(2) {
        let [keyword, value] = pair else { continue };
        if keyword.eq_ignore_ascii_case("name") {
            found.title = Some(value.clone());
            break;
        }
        if keyword.eq_ignore_ascii_case("lookup") {
            found.lookup_key.get_or_insert_with(|| value.clone());
        }
    }
    Some(found)
}

/// The last entry for this map: what follows its name, and its block.
pub(crate) fn map_entry<'a>(
    tokens: &'a [String],
    marker: &str,
) -> Option<(&'a [String], &'a [String])> {
    let keyword = tokens.windows(2).rposition(|pair| {
        matches!(pair, [keyword, name]
            if keyword.eq_ignore_ascii_case("map")
                && name.eq_ignore_ascii_case(marker))
    })?;
    let (header, rest) = split_at_token(tokens.get(keyword + 2..)?, "{")?;
    let (block, _) = split_at_token(rest, "}")?;
    Some((header, block))
}

/// Splits around the first `token`, leaving it out of both parts.
fn split_at_token<'a>(
    tokens: &'a [String],
    token: &str,
) -> Option<(&'a [String], &'a [String])> {
    let at = tokens.iter().position(|candidate| candidate == token)?;
    Some((tokens.get(..at)?, tokens.get(at + 1..)?))
}

/// The words, texts and braces of a `MAPINFO` or `UMAPINFO` lump.
pub(crate) fn mapinfo_tokens(source: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '=' => {}
            _ if character.is_whitespace() => {}
            '/' if chars.peek() == Some(&'/') => skip_line(&mut chars),
            '{' | '}' => tokens.push(character.to_string()),
            '"' => tokens.push(quoted_text(&mut chars)),
            _ => tokens.push(bare_word(character, &mut chars)),
        }
    }
    tokens
}

fn skip_line(chars: &mut Peekable<Chars<'_>>) {
    for character in chars {
        if character == '\n' {
            break;
        }
    }
}

/// Reads up to the closing quote; a backslash keeps the next character.
fn quoted_text(chars: &mut Peekable<Chars<'_>>) -> String {
    let mut text = String::new();
    while let Some(character) = chars.next() {
        match character {
            '"' => break,
            '\\' => text.extend(chars.next()),
            _ => text.push(character),
        }
    }
    text
}

fn bare_word(first: char, chars: &mut Peekable<Chars<'_>>) -> String {
    let mut word = String::from(first);
    while let Some(character) = chars.next_if(|next| {
        !next.is_whitespace() && !matches!(next, '=' | '{' | '}')
    }) {
        word.push(character);
    }
    word
}

fn language_value(source: &str, key: &str) -> Option<String> {
    source.lines().find_map(|line| {
        let line = line.split("//").next()?.trim();
        let (candidate, value) = line.split_once('=')?;
        let candidate = candidate.trim().trim_start_matches('$');
        if !candidate.eq_ignore_ascii_case(key) {
            return None;
        }
        let value = value.trim();
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        Some(value.replace("\\\"", "\"").replace("\\\\", "\\"))
    })
}
