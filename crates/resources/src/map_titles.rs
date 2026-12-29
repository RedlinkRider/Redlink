//! Resolution of text titles for mounted maps.

use redlink_definitions::{GameMission, Setting, classic_map_title};

use crate::map_text::{Token, tokens};
use crate::{LumpName, Namespace, ResourceId, ResourceStore};

impl ResourceStore {
    /// Resolves a map title from mounted metadata or the classic title table,
    /// as the automap shows it. Returns `None` if the caller should display
    /// the map marker alone. See the [example](Self::mount_game).
    ///
    /// A `levelname` of `UMAPINFO` follows its `label`, or else the marker.
    /// It wins over the `MAPINFO` of the same WAD and of earlier ones.
    #[must_use]
    pub fn map_title(&self, marker: &str) -> Option<String> {
        let source = lump_text(self, "MAPINFO")
            .and_then(|mapinfo| mapinfo_title_source(mapinfo, marker))
            .unwrap_or_default();
        let entry_title = self.entry_title(marker);
        if source.title.is_some()
            && (entry_title.is_none() || self.mapinfo_is_newer(marker))
        {
            return source.title;
        }
        if entry_title.is_some() {
            return entry_title;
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

impl ResourceStore {
    /// The title from a map's `UMAPINFO` entry, with its label.
    fn entry_title(&self, marker: &str) -> Option<String> {
        let entry = self.game_definitions().map_entry(marker)?;
        let title = entry.title.as_deref()?;
        Some(match &entry.label {
            Some(Setting::Cleared) => title.to_owned(),
            Some(Setting::Given(label)) => format!("{label}: {title}"),
            None => format!("{}: {title}", marker.to_ascii_uppercase()),
        })
    }

    /// Whether the `MAPINFO` in use is from a later WAD than the map's
    /// `UMAPINFO` entry.
    fn mapinfo_is_newer(&self, marker: &str) -> bool {
        let mapinfo = LumpName::parse("MAPINFO")
            .ok()
            .and_then(|name| self.find(Namespace::Global, name));
        mapinfo.map(ResourceId::mount) > self.map_entry_mount(marker)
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
    let text = |token: &Token| token.clone().into_text();
    let mut found = match header {
        [keyword, rest @ ..] if keyword.is_word("lookup") => {
            TitleSource { title: None, lookup_key: rest.first().map(text) }
        }
        _ => TitleSource { title: header.first().map(text), lookup_key: None },
    };
    for pair in block.windows(2) {
        let [keyword, value] = pair else { continue };
        if keyword.is_word("name") {
            found.title = Some(text(value));
            break;
        }
        if keyword.is_word("lookup") {
            found.lookup_key.get_or_insert_with(|| text(value));
        }
    }
    Some(found)
}

/// The words, texts and braces of a lump.
fn mapinfo_tokens(source: &str) -> Vec<Token> {
    tokens(source)
        .into_iter()
        .map(|(_, token)| token)
        .filter(|token| !matches!(token, Token::Mark('=' | ',')))
        .collect()
}

/// The last entry for this map: what follows its name, and its block.
fn map_entry<'a>(
    tokens: &'a [Token],
    marker: &str,
) -> Option<(&'a [Token], &'a [Token])> {
    let keyword = tokens.windows(2).rposition(|pair| {
        matches!(pair, [keyword, name]
            if keyword.is_word("map") && name.reads(marker))
    })?;
    let (header, rest) = split_at_mark(tokens.get(keyword + 2..)?, '{')?;
    let (block, _) = split_at_mark(rest, '}')?;
    Some((header, block))
}

/// Splits around the first `mark`, leaving it out of both parts.
fn split_at_mark(tokens: &[Token], mark: char) -> Option<(&[Token], &[Token])> {
    let at = tokens.iter().position(|it| *it == Token::Mark(mark))?;
    Some((tokens.get(..at)?, tokens.get(at + 1..)?))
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
