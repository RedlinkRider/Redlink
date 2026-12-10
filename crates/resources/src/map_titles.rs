//! Resolution of text titles for mounted maps.

use redlink_definitions::{GameMission, classic_map_title};

use crate::{LumpName, Namespace, ResourceStore};

impl ResourceStore {
    /// Resolves a map title from mounted metadata or the classic title table.
    /// Returns `None` if the caller should display the map marker alone.
    #[must_use]
    pub fn map_title(&self, marker: &str) -> Option<String> {
        let (direct_title, lookup_key) = lump_text(self, "MAPINFO")
            .and_then(|mapinfo| mapinfo_title_source(mapinfo, marker))
            .unwrap_or_default();
        if let Some(title) = direct_title {
            return Some(title);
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
        let key = lookup_key.as_deref().or(default_key.as_deref())?;
        let language = lump_text(self, "LANGUAGE");
        language
            .and_then(|source| language_value(source, key))
            .or_else(|| lump_text(self, key).map(str::to_owned))
            .or_else(|| {
                default_key
                    .as_deref()
                    .and_then(|key| classic_map_title(game, key))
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

fn mapinfo_title_source(
    source: &str,
    marker: &str,
) -> Option<(Option<String>, Option<String>)> {
    let tokens = mapinfo_tokens(source);
    let marker_index = tokens
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            let [keyword, candidate] = pair else { return None };
            (keyword.eq_ignore_ascii_case("map")
                && candidate.eq_ignore_ascii_case(marker))
            .then_some(index + 1)
        })
        .next_back()?;
    let open = tokens
        .iter()
        .enumerate()
        .skip(marker_index + 1)
        .find(|(_, token)| token.as_str() == "{")?
        .0;
    let header = tokens.get(marker_index + 1..open)?;
    let (header_title, mut lookup) = if header
        .first()
        .is_some_and(|token| token.eq_ignore_ascii_case("lookup"))
    {
        (None, header.get(1).cloned())
    } else {
        (header.first().cloned(), None)
    };
    let close = tokens
        .iter()
        .enumerate()
        .skip(open + 1)
        .find(|(_, token)| token.as_str() == "}")?
        .0;
    let block = tokens.get(open + 1..close)?;
    for pair in block.windows(2) {
        let [keyword, value] = pair else { continue };
        if keyword.eq_ignore_ascii_case("name") {
            return Some((Some(value.clone()), lookup));
        }
        if keyword.eq_ignore_ascii_case("lookup") {
            lookup.get_or_insert_with(|| value.clone());
        }
    }
    Some((header_title, lookup))
}

fn mapinfo_tokens(source: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(character) = chars.next() {
        if character.is_whitespace() || character == '=' {
            continue;
        }
        if character == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for character in chars.by_ref() {
                if character == '\n' {
                    break;
                }
            }
            continue;
        }
        if character == '{' || character == '}' {
            tokens.push(character.to_string());
            continue;
        }
        if character == '"' {
            let mut value = String::new();
            let mut escaped = false;
            for character in chars.by_ref() {
                if escaped {
                    value.push(character);
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == '"' {
                    break;
                } else {
                    value.push(character);
                }
            }
            tokens.push(value);
            continue;
        }
        let mut token = String::from(character);
        while chars.peek().is_some_and(|next| {
            !next.is_whitespace()
                && *next != '='
                && *next != '{'
                && *next != '}'
        }) {
            let Some(next) = chars.next() else { break };
            token.push(next);
        }
        tokens.push(token);
    }
    tokens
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
