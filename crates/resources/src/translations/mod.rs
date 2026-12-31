//! Tables that give pictures other colors, from `translation` lumps or built
//! in. Follows the ID24 specification, version 0.99.2:
//! <https://github.com/doom-cross-port-collab/id24>.

use redlink_definitions::LumpName;
use serde_json::Value;
use tracing::warn;

use crate::json_lump::{JsonLump, JsonLumpError};
use crate::{IndexedImage, Namespace, ResourceStore};

#[cfg(test)]
mod tests;

/// A palette translation: which color takes the place of each one.
///
/// ```
/// use redlink_resources::{LumpName, ResourceStore};
///
/// let store = ResourceStore::new();
/// let red = store.palette_translation(LumpName::parse("T_RED")?);
/// // The greens of the player's armor turn into reds.
/// assert_eq!(red.ok_or("no such table")?.table[0x70..0x73], [0x20, 0x21, 0x22]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteTranslation {
    /// The DeHackEd name of the text that names it.
    pub name: Option<String>,
    /// What is behind the face of a player in these colors.
    pub status_bar_back: PlayerBack,
    /// What is behind such a player on the screens between maps.
    pub intermission_back: PlayerBack,
    /// The new palette index for each palette index.
    pub table: [u8; 256],
}

/// The picture behind a player of some color. See the
/// [example](PaletteTranslation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerBack {
    /// The picture, if there is one.
    pub picture: Option<LumpName>,
    /// Whether the table gives that its colors, too.
    pub translated: bool,
}

/// A table that needs no lump.
struct BuiltIn {
    name: &'static str,
    /// Which colors the 16 greens of the player's armor turn into.
    first: u8,
    count: u8,
    /// Which player's backgrounds it shows.
    player: u8,
}

const fn built_in(
    name: &'static str,
    first: u8,
    count: u8,
    player: u8,
) -> BuiltIn {
    BuiltIn { name, first, count, player }
}

/// The first four are those of the original's players. Source:
/// `R_InitTranslationTables`, and the ranges in ID24's specification.
const BUILT_IN: [BuiltIn; 8] = [
    built_in("T_GREEN", 0x70, 16, 0),
    built_in("T_INDIGO", 0x60, 16, 1),
    built_in("T_BROWN", 0x40, 16, 2),
    built_in("T_RED", 0x20, 16, 3),
    built_in("T_YELLOW", 160, 8, 0),
    built_in("T_BLUE", 196, 12, 0),
    built_in("T_NAVY", 240, 8, 0),
    built_in(MAGENTA, 250, 6, 0),
];

/// Boom's colors for texts: which ones the 16 reds of Doom's small letters turn
/// into. Source: the lumps of these names that Boom brings.
const TEXT_COLORS: [(&str, u8, u8); 14] = [
    ("CRBRICK", 16, 32),
    ("CRTAN", 48, 32),
    ("CRGRAY", 80, 32),
    ("CRGREEN", 112, 16),
    ("CRBROWN", 128, 16),
    ("CRGOLD", 160, 8),
    ("CRRED", 176, 16),
    ("CRBLUE", 196, 8),
    ("CRORANGE", 208, 16),
    ("CRYELLOW", 224, 8),
    ("CRBLUE2", 200, 8),
    ("CRBLACK", 104, 8),
    ("CRPURPLE", 251, 4),
    ("CRWHITE", 80, 8),
];

/// `T_MAGENTA` of the specification, cut to the length of a lump name.
const MAGENTA: &str = "T_MAGENT";

/// The table that `text` names if it is the one with too long a name.
pub(crate) fn long_table_name(text: &str) -> Option<LumpName> {
    let named = text.trim().eq_ignore_ascii_case("T_MAGENTA");
    named.then(|| LumpName::parse(MAGENTA).ok()).flatten()
}

/// The reds of the small letters, and darker browns at their edges, which take
/// the darkest color.
const LETTER_REDS: std::ops::Range<u8> = 176..192;
const LETTER_EDGES: [usize; 4] = [44, 45, 47, 67];

/// The greens of the player's armor.
const PLAYER_GREENS: std::ops::Range<u8> = 0x70..0x80;

impl ResourceStore {
    /// The table `name`: that of a lump, or else a built-in one. `None` if
    /// there is neither, or the lump is malformed, which is logged.
    /// See the [example](PaletteTranslation).
    #[must_use]
    pub fn palette_translation(
        &self,
        name: LumpName,
    ) -> Option<PaletteTranslation> {
        let Some(id) = self.find(Namespace::Global, name) else {
            let table = BUILT_IN.iter().find(|it| it.name == name.as_str());
            let table = table
                .map(BuiltIn::translation)
                .or_else(|| text_color(name.as_str()));
            if table.is_none() {
                warn!("there is no palette translation {name}");
            }
            return table;
        };
        let bytes = self.bytes(id).ok()?;
        // Boom's tables are the bare 256 bytes.
        if let Ok(table) = bytes.try_into() {
            return Some(PaletteTranslation::bare(table));
        }
        let source = self.mount_source(id.mount()).unwrap_or_default();
        PaletteTranslation::read(source, name, bytes)
    }

    /// The name of the table for things that take the colors of the player
    /// `number`, counted from 0. The first one's things keep their own.
    /// A `GAMECONF` lump can name others than the original's.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    ///
    /// let store = ResourceStore::new();
    /// let third = store.player_translation(2).ok_or("no such player")?;
    /// assert_eq!(third.as_str(), "T_BROWN");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn player_translation(&self, number: usize) -> Option<LumpName> {
        let named = &self.game_conf().player_translations;
        match named.len() {
            0 => LumpName::parse(BUILT_IN.get(number)?.name).ok(),
            count => named.get(number % count).copied(),
        }
    }
}

/// The table that leaves all colors but the 16 of `from`, which spread over
/// the `count` colors from `first` on.
fn spread(from: std::ops::Range<u8>, first: u8, count: u8) -> [u8; 256] {
    let mut table = std::array::from_fn(|index| index as u8);
    for (step, old) in (0..16_u16).zip(from) {
        if let Some(color) = table.get_mut(usize::from(old)) {
            // At most 255, the last color of the last range.
            *color = first + (step * u16::from(count) / 16) as u8;
        }
    }
    table
}

fn text_color(name: &str) -> Option<PaletteTranslation> {
    let (_, first, count) = TEXT_COLORS.iter().find(|(it, ..)| *it == name)?;
    let mut table = spread(LETTER_REDS, *first, *count);
    let darkest = first + (15 * u16::from(*count) / 16) as u8;
    for edge in LETTER_EDGES {
        if let Some(color) = table.get_mut(edge) {
            *color = darkest;
        }
    }
    Some(PaletteTranslation::bare(table))
}

impl BuiltIn {
    fn translation(&self) -> PaletteTranslation {
        let table = spread(PLAYER_GREENS, self.first, self.count);
        let back = |picture: &str| PlayerBack {
            picture: LumpName::parse(&format!("{picture}{}", self.player)).ok(),
            // The other tables borrow the first player's picture.
            translated: self.player == 0 && self.first != PLAYER_GREENS.start,
        };
        PaletteTranslation {
            name: None,
            status_bar_back: back("STFB"),
            intermission_back: back("STPB"),
            table,
        }
    }
}

impl PaletteTranslation {
    fn bare(table: [u8; 256]) -> Self {
        let back = PlayerBack::default();
        Self {
            name: None,
            status_bar_back: back,
            intermission_back: back,
            table,
        }
    }

    /// `image` in the new colors. True colors stay as they are.
    ///
    /// ```
    /// use redlink_resources::{IndexedImage, LumpName, ResourceStore};
    ///
    /// let red = ResourceStore::new().palette_translation(LumpName::parse("T_RED")?);
    /// let green = IndexedImage {
    ///     width: 2, height: 1, left_offset: 0, top_offset: 0,
    ///     pixels: vec![0x70, 4], coverage: vec![255; 2], colors: None,
    /// };
    /// assert_eq!(red.ok_or("no such table")?.apply(green).pixels, [0x20, 4]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn apply(&self, mut image: IndexedImage) -> IndexedImage {
        for pixel in &mut image.pixels {
            if let Some(color) = self.table.get(usize::from(*pixel)) {
                *pixel = *color;
            }
        }
        image
    }

    fn read(source: &str, name: LumpName, lump: &[u8]) -> Option<Self> {
        match Self::parse(lump) {
            Ok((translation, problems)) => {
                for problem in problems {
                    warn!(source, "{name}: {problem}");
                }
                translation
            }
            Err(error) => {
                warn!(
                    source,
                    "ignoring the palette translation {name}: {error}"
                );
                None
            }
        }
    }

    /// The table of a lump if that is sound, and what is wrong with it.
    fn parse(
        lump: &[u8],
    ) -> Result<(Option<Self>, Vec<String>), JsonLumpError> {
        let lump = JsonLump::read(lump, "translation", [1, 0, 0])?;
        let mut problems = Vec::new();
        let mut translation = Self {
            name: None,
            status_bar_back: PlayerBack::default(),
            intermission_back: PlayerBack::default(),
            table: [0; 256],
        };
        let mut table = Err("");
        for (key, value) in &lump.data {
            let Self { status_bar_back, intermission_back, .. } =
                &mut translation;
            let read = match key.as_str() {
                "name" => read_name(value).map(|it| translation.name = it),
                "sbarback" => {
                    picture(value).map(|it| status_bar_back.picture = it)
                }
                "sbartranslate" => {
                    flag(value).map(|it| status_bar_back.translated = it)
                }
                "interback" => {
                    picture(value).map(|it| intermission_back.picture = it)
                }
                "intertranslate" => {
                    flag(value).map(|it| intermission_back.translated = it)
                }
                "table" => {
                    table = read_table(value);
                    table.map(|_| ())
                }
                "comment" => Ok(()),
                _ => Err("is not supported"),
            };
            if let Err(problem) = read {
                let line = lump.line_of(key);
                problems.push(format!("line {line}: `{key}` {problem}"));
            }
        }
        if !lump.data.contains_key("table") {
            problems.push("it has no `table`".to_owned());
        }
        let translation = table.ok().map(|table| Self { table, ..translation });
        Ok((translation, problems))
    }
}

type Read<T> = Result<T, &'static str>;

fn read_name(value: &Value) -> Read<Option<String>> {
    match value {
        Value::Null => Ok(None),
        Value::String(name) => Ok(Some(name.clone())),
        _ => Err("needs a name"),
    }
}

fn picture(value: &Value) -> Read<Option<LumpName>> {
    if value.is_null() {
        return Ok(None);
    }
    let name = value.as_str().and_then(|name| LumpName::parse(name).ok());
    name.map(Some).ok_or("needs the name of a lump")
}

fn flag(value: &Value) -> Read<bool> {
    value.as_bool().ok_or("needs to be true or false")
}

fn read_table(value: &Value) -> Read<[u8; 256]> {
    let index = |value: &Value| u8::try_from(value.as_u64()?).ok();
    let table: Option<Vec<u8>> =
        value.as_array().and_then(|list| list.iter().map(index).collect());
    table
        .and_then(|table| table.try_into().ok())
        .ok_or("needs 256 numbers from 0 to 255")
}
