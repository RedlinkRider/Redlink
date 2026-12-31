//! Status bars that a WAD defines, drawn from plain values.

use std::collections::HashMap;

use redlink_render::ScreenSprite;
use redlink_resources::{
    LumpName, StatusBar, StatusBarElement, StatusBarWidget, StatusBars,
    Translucency,
};

use crate::{Face, SCREEN_HEIGHT, ScreenPictures};
use fonts::{NumberFont, TextFont};
use layout::Painter;

mod carousel;
mod fonts;
mod layout;
mod pictures;
#[cfg(test)]
mod tests;
mod values;

pub use carousel::{StatusBarCarousel, StatusBarIcon};
pub use pictures::StatusBarPictures;
pub use values::{
    StatusBarAmmo, StatusBarCount, StatusBarPower, StatusBarValues,
    StatusBarWeapon,
};

/// The width of a 4:3 screen that is 200 high.
const CLASSIC_WIDTH: f32 = 320.0;

/// The fonts that the status bars of a WAD use.
#[derive(Clone, Debug)]
pub struct StatusBarArt {
    number_fonts: Vec<NumberFont>,
    text_fonts: Vec<TextFont>,
    /// How see-through elements mix with what lies behind them, by table.
    mixing: HashMap<LumpName, Translucency>,
    /// The same for those that name no table.
    usual_mixing: Option<Translucency>,
}

/// Adds how the tables that `elements` name mix colors.
fn find_mixing(
    elements: &[StatusBarElement],
    mixing: &impl Fn(Option<LumpName>) -> Option<Translucency>,
    found: &mut HashMap<LumpName, Translucency>,
) {
    for element in elements {
        if let Some(table) = element.transparency
            && !found.contains_key(&table)
            && let Some(shares) = mixing(Some(table))
        {
            found.insert(table, shares);
        }
        find_mixing(&element.children, mixing, found);
    }
}

/// What a status bar can call the map. Empty texts do not show.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StatusBarTitles {
    pub title: String,
    /// What stands for the map, such as its marker.
    pub label: String,
    pub author: String,
}

/// A part of what a widget shows, such as one of three counts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StatusBarPart {
    /// What stands before the value.
    pub label: String,
    pub value: String,
    /// Whether they are green instead of the color of the widget.
    pub green_label: bool,
    pub green_value: bool,
}

/// What the small map of a status bar shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatusBarMinimap {
    /// How many map units it shows from its left to its right.
    pub units_across: f32,
    /// How much black covers what lies behind it, from 0 to 1.
    pub darkness: f32,
}

/// What a status bar shows, and where.
#[derive(Clone, Copy, Debug)]
pub struct StatusBarScene<'a> {
    pub art: &'a StatusBarArt,
    pub pictures: &'a ScreenPictures,
    pub values: &'a StatusBarValues,
    pub titles: &'a StatusBarTitles,
    /// What the widgets show. Those that are missing show nothing.
    pub widgets: &'a [(StatusBarWidget, Vec<StatusBarPart>)],
    pub carousel: &'a StatusBarCarousel,
    /// The time on the map, which animations follow.
    pub level_tics: u32,
    pub face: Face,
    /// The width of a screen that is 200 high.
    pub screen_width: f32,
}

impl StatusBarArt {
    /// `mixing` says how the lump of a table mixes colors, or the table of the
    /// game with `None`.
    #[must_use]
    pub fn new(
        bars: &StatusBars,
        pictures: &ScreenPictures,
        mixing: impl Fn(Option<LumpName>) -> Option<Translucency>,
    ) -> Self {
        let number_fonts = bars.number_fonts.iter();
        let mut tables = HashMap::new();
        for bar in &bars.bars {
            find_mixing(&bar.elements, &mixing, &mut tables);
        }
        Self {
            mixing: tables,
            usual_mixing: mixing(None),
            number_fonts: number_fonts
                .map(|font| NumberFont::new(font, pictures))
                .collect(),
            text_fonts: bars
                .hud_fonts
                .iter()
                .map(|font| TextFont::new(font, pictures))
                .collect(),
        }
    }
}

impl StatusBarScene<'_> {
    /// Appends what `bar` shows. Its places are those of a 320 by 200 page in
    /// the middle of the screen, which shrinks on screens narrower than 4:3:
    /// a bar toward its own top, as Doom's does, and a HUD that lies over the
    /// view toward the middle of the screen.
    ///
    /// Returns what the bar's small map shows, if it has one: the rectangle is
    /// among the sprites, with [`ScreenShade::SmallMap`](redlink_render::ScreenShade::SmallMap).
    pub fn append(
        &self,
        output: &mut Vec<ScreenSprite>,
        bar: &StatusBar,
    ) -> Option<StatusBarMinimap> {
        let (top, fixed) = if bar.fullscreen {
            (0.0, SCREEN_HEIGHT * 0.5)
        } else {
            let top = SCREEN_HEIGHT - f32::from(bar.height);
            (top, top)
        };
        let scale = (self.screen_width / CLASSIC_WIDTH).min(1.0);
        let left = (self.screen_width - CLASSIC_WIDTH * scale) * 0.5;
        if !bar.fullscreen {
            self.fill(output, bar.flat, top);
        }
        let (sprites, minimap) = Painter::new(self).paint(&bar.elements, top);
        output.extend(sprites.into_iter().map(|sprite| {
            let [x, y] = sprite.position;
            ScreenSprite {
                position: [left + x * scale, fixed + (y - fixed) * scale],
                scale: sprite.scale.map(|it| it * scale),
                ..sprite
            }
        }));
        minimap
    }

    /// Tiles the flat of a bar from its `top` to the bottom of the screen.
    /// The renderer has filled that with the border flat of the game.
    fn fill(
        &self,
        output: &mut Vec<ScreenSprite>,
        flat: Option<LumpName>,
        top: f32,
    ) {
        let flat = flat.and_then(|flat| self.pictures.get(flat));
        let Some(flat) = flat.filter(|it| it.width > 0 && it.height > 0) else {
            return;
        };
        let tiles = |length: f32, size: u16| {
            let count = (length / f32::from(size)).ceil() as u16;
            (0..count).map(move |tile| f32::from(tile) * f32::from(size))
        };
        for down in tiles(SCREEN_HEIGHT - top, flat.height) {
            output.extend(
                tiles(self.screen_width, flat.width)
                    .map(|across| flat.sprite_at([across, top + down], 1.0)),
            );
        }
    }
}
