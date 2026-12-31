//! The status bars that a WAD defines in its `SBARDEF` lump. Follows the ID24
//! specification, version 0.99.2, and the community's version 1.2.0 of the
//! lump: <https://github.com/doom-cross-port-collab/id24>.

use redlink_definitions::LumpName;
use serde_json::Value;
use tracing::warn;

use crate::json_lump::{
    JsonLump, JsonLumpError, Object, Reader, flag, optional_name,
};
use crate::{Namespace, ResourceStore};

mod conditions;
mod elements;
#[cfg(test)]
mod tests;
mod widgets;

pub use conditions::{StatusBarCondition, StatusBarTest};
pub use elements::{
    StatusBarAlign, StatusBarAlignment, StatusBarCrop, StatusBarElement,
    StatusBarElementKind, StatusBarFrame, StatusBarNumber, WideSide,
};
pub use widgets::{MinimapBackground, StatusBarText, StatusBarWidget};

/// The status bars of a WAD and the fonts they use.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusBars {
    /// The fonts for numbers.
    pub number_fonts: Vec<StatusBarFont>,
    /// The fonts for texts.
    pub hud_fonts: Vec<StatusBarFont>,
    /// The bars; at least one. View sizes up to 10 show the first one, each
    /// larger one the next.
    pub bars: Vec<StatusBar>,
}

/// A set of pictures, one for each letter or digit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusBarFont {
    /// What elements call it.
    pub name: String,
    /// How the names of its pictures start.
    pub stem: String,
    /// How much room each letter takes.
    pub spacing: GlyphSpacing,
}

/// The fonts of a lump, which its elements name.
#[derive(Default)]
struct Fonts {
    numbers: Vec<StatusBarFont>,
    hud: Vec<StatusBarFont>,
}

/// How much room each letter of a font takes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GlyphSpacing {
    /// That of the zero.
    Zero,
    /// That of the widest letter.
    Widest,
    /// Its own width.
    Own,
}

/// A status bar, or a HUD that lies over the whole view.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusBar {
    /// What editors and menus call it.
    pub name: Option<String>,
    /// How many of the 200 rows it takes, from the bottom.
    pub height: u16,
    /// Whether it lies over the view, from the top of the screen, instead of
    /// below it.
    pub fullscreen: bool,
    /// The flat beside a bar on wide screens, if not the game's own.
    pub flat: Option<LumpName>,
    /// What it shows, from back to front.
    pub elements: Vec<StatusBarElement>,
}

impl ResourceStore {
    /// The status bars of the last mounted `SBARDEF` lump; `None` without a
    /// lump that has some. The first call after a mount logs what the lump
    /// gets wrong.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    ///
    /// assert!(ResourceStore::new().status_bars().is_none());
    /// ```
    #[must_use]
    pub fn status_bars(&self) -> Option<&StatusBars> {
        let read = || {
            let name = LumpName::parse("SBARDEF").ok()?;
            let lump = self.find(Namespace::Global, name)?;
            let source = self.mount_source(lump.mount()).unwrap_or_default();
            let (bars, problems) = match read(self.bytes(lump).ok()?) {
                Ok(read) => read,
                Err(error) => {
                    warn!(source, "ignoring an SBARDEF lump: {error}");
                    return None;
                }
            };
            for problem in problems {
                warn!(source, "SBARDEF: {problem}");
            }
            (!bars.bars.is_empty()).then_some(bars)
        };
        self.status_bars.get_or_init(read).as_ref()
    }
}

/// The status bars of a lump, and what is wrong with it.
fn read(lump: &[u8]) -> Result<(StatusBars, Vec<String>), JsonLumpError> {
    let lump = JsonLump::read(lump, "statusbar", [1, 2, 0])?;
    let mut reader = Reader::<Fonts>::new(&lump);
    reader.check_fields(
        "data",
        &lump.data,
        &["numberfonts", "hudfonts", "statusbars", "comment"],
    );
    reader.shared.numbers =
        reader.list(&lump.data, "numberfonts", "a font", |_, it| font(it));
    reader.shared.hud =
        reader.list(&lump.data, "hudfonts", "a font", |_, it| font(it));
    let bars =
        reader.list(&lump.data, "statusbars", "a status bar", status_bar);
    if bars.is_empty() {
        reader.report("there is no status bar");
    }
    let bars = StatusBars {
        number_fonts: reader.shared.numbers,
        hud_fonts: reader.shared.hud,
        bars,
    };
    Ok((bars, reader.problems))
}

fn font(font: &Object) -> Result<StatusBarFont, String> {
    let text = |key| {
        let text = font.get(key).and_then(Value::as_str);
        text.map(str::to_owned).ok_or_else(|| format!("`{key}` needs a text"))
    };
    Ok(StatusBarFont {
        name: text("name")?,
        stem: text("stem")?,
        spacing: match font.get("type").and_then(Value::as_u64) {
            Some(0) => GlyphSpacing::Zero,
            Some(1) => GlyphSpacing::Widest,
            Some(2) => GlyphSpacing::Own,
            _ => return Err("`type` needs to be 0, 1 or 2".to_owned()),
        },
    })
}

fn status_bar<'a>(
    reader: &mut Reader<'a, Fonts>,
    bar: &'a Object,
) -> Result<StatusBar, String> {
    reader.check_fields(
        "status bar",
        bar,
        &[
            "name",
            "height",
            "fullscreenrender",
            "fillflat",
            "children",
            "comment",
        ],
    );
    let height = bar.get("height").and_then(Value::as_u64);
    Ok(StatusBar {
        name: bar.get("name").and_then(Value::as_str).map(str::to_owned),
        height: height
            .and_then(|it| u16::try_from(it).ok())
            .filter(|it| *it <= 200)
            .ok_or("`height` needs a number from 0 to 200")?,
        fullscreen: flag(bar, "fullscreenrender")?,
        flat: optional_name(bar, "fillflat")?,
        elements: reader.elements(bar),
    })
}
