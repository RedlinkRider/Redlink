//! Status bars that a WAD defines, drawn from plain values.

use redlink_render::ScreenSprite;
use redlink_resources::{StatusBar, StatusBars};

use crate::{Face, SCREEN_HEIGHT, ScreenPictures};
use fonts::NumberFont;
use layout::Painter;

mod fonts;
mod layout;
#[cfg(test)]
mod tests;
mod values;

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
}

/// What a status bar shows, and where.
#[derive(Clone, Copy, Debug)]
pub struct StatusBarScene<'a> {
    pub art: &'a StatusBarArt,
    pub pictures: &'a ScreenPictures,
    pub values: &'a StatusBarValues,
    pub face: Face,
    /// The width of a screen that is 200 high.
    pub screen_width: f32,
}

impl StatusBarArt {
    #[must_use]
    pub fn new(bars: &StatusBars, pictures: &ScreenPictures) -> Self {
        let number_fonts = bars.number_fonts.iter();
        Self {
            number_fonts: number_fonts
                .map(|font| NumberFont::new(font, pictures))
                .collect(),
        }
    }
}

impl StatusBarScene<'_> {
    /// Appends what `bar` shows. Its places are those of a 320 by 200 page in
    /// the middle of the screen, which shrinks on screens narrower than 4:3:
    /// a bar toward its own top, as Doom's does, and a HUD that lies over the
    /// view toward the middle of the screen.
    pub fn append(&self, output: &mut Vec<ScreenSprite>, bar: &StatusBar) {
        let (top, fixed) = if bar.fullscreen {
            (0.0, SCREEN_HEIGHT * 0.5)
        } else {
            let top = SCREEN_HEIGHT - f32::from(bar.height);
            (top, top)
        };
        let scale = (self.screen_width / CLASSIC_WIDTH).min(1.0);
        let left = (self.screen_width - CLASSIC_WIDTH * scale) * 0.5;
        let sprites = Painter::new(self).paint(&bar.elements, top);
        output.extend(sprites.into_iter().map(|sprite| {
            let [x, y] = sprite.position;
            ScreenSprite {
                position: [left + x * scale, fixed + (y - fixed) * scale],
                scale: sprite.scale.map(|it| it * scale),
                ..sprite
            }
        }));
    }
}
