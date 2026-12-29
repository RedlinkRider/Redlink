//! What the menu pages draw, from plain values, and which row a point is on.

mod classic_options;
mod main_menu;
mod options;

pub use classic_options::{
    ClassicOptionsContents, ClassicOptionsPage, ClassicOptionsRows, Thermometer,
};
pub use main_menu::{
    EpisodeRow, MainMenu, MainMenuContents, MainMenuItem, MenuMessage,
    MenuPage, MessageText, main_menu_picture_names,
};
pub use options::{OptionsContents, OptionsLayout, OptionsPage, OptionsRow};

use crate::{FittedText, ScreenFont, ScreenPicture, ScreenPictures};
use redlink_render::ScreenSprite;
use redlink_resources::LumpName;

/// Distance between the rows of a classic menu. Source: `LINEHEIGHT`.
const ITEM_STEP: f32 = 16.0;
const SKULL_FRAME_SECONDS: f32 = 8.0 / 35.0;
/// Where the skull stands from the left end and top of the selected row.
const SKULL_OFFSET: [f32; 2] = [-32.0, -5.0];

/// The skull beside the selected row, which blinks its eyes. Source:
/// `M_Drawer`, `skullName`.
pub struct SkullCursor {
    frames: [Option<ScreenPicture>; 2],
    frame: usize,
    elapsed: f32,
}

impl SkullCursor {
    pub fn new(pictures: &ScreenPictures) -> Self {
        Self {
            frames: ["M_SKULL1", "M_SKULL2"]
                .map(|name| picture(pictures, name)),
            frame: 0,
            elapsed: 0.0,
        }
    }

    pub fn advance(&mut self, elapsed: f32) {
        self.elapsed += elapsed.max(0.0);
        while self.elapsed >= SKULL_FRAME_SECONDS {
            self.elapsed -= SKULL_FRAME_SECONDS;
            self.frame = (self.frame + 1) % self.frames.len();
        }
    }

    /// Draws the skull beside row `selected` of the menu at `origin`, or `>`
    /// without its picture.
    fn draw(&self, page: &mut Page<'_>, origin: [f32; 2], selected: usize) {
        let position = [
            origin[0] + SKULL_OFFSET[0],
            origin[1] + SKULL_OFFSET[1] + selected as f32 * ITEM_STEP,
        ];
        let picture = self.frames.get(self.frame).copied().flatten();
        if !page.picture(picture, position) {
            page.text(">", position);
        }
    }
}

/// A picture, and the text that stands in when the WAD lacks it.
struct Label {
    picture: Option<ScreenPicture>,
    text: String,
    /// What the text is scaled by.
    size: f32,
}

impl Label {
    fn new(
        pictures: &ScreenPictures,
        name: &str,
        text: impl Into<String>,
    ) -> Self {
        Self { picture: picture(pictures, name), text: text.into(), size: 1.0 }
    }

    /// A text without a picture, on one line that shrinks to half its size at
    /// most to fit `width`.
    fn fitted(font: &ScreenFont, text: &str, width: f32) -> Self {
        let row = f32::from(font.line_height());
        let FittedText { lines, size } = font.fit(text, [width, row], row);
        let text = lines.into_iter().next().unwrap_or_default();
        Self { picture: None, text, size }
    }

    fn draw(&self, page: &mut Page<'_>, origin: [f32; 2]) {
        if !page.picture(self.picture, origin) {
            page.scaled_text(&self.text, origin, self.size);
        }
    }

    /// Whether `point` is on the label's row, drawn at `top`.
    fn hit(&self, point: [f32; 2], top: f32) -> bool {
        let height =
            self.picture.map_or(8.0, |picture| f32::from(picture.height));
        row_hit(point, top, height)
    }
}

/// A page being drawn: pictures go straight to the output, and text over them
/// at the end.
struct Page<'a> {
    font: &'a ScreenFont,
    output: &'a mut Vec<ScreenSprite>,
    text: Vec<ScreenSprite>,
}

impl<'a> Page<'a> {
    const fn new(
        font: &'a ScreenFont,
        output: &'a mut Vec<ScreenSprite>,
    ) -> Self {
        Self { font, output, text: Vec::new() }
    }

    /// Draws `picture` and returns whether there was one.
    fn picture(
        &mut self,
        picture: Option<ScreenPicture>,
        origin: [f32; 2],
    ) -> bool {
        append_picture(picture, origin, self.output)
    }

    fn text(&mut self, text: &str, position: [f32; 2]) {
        self.text.extend(self.font.layout(text, position));
    }

    fn scaled_text(&mut self, text: &str, position: [f32; 2], size: f32) {
        let sprites = self.font.layout_scaled(text, position, size);
        self.text.extend(sprites);
    }

    fn finish(self) {
        self.output.extend(self.text);
    }
}

fn picture(pictures: &ScreenPictures, name: &str) -> Option<ScreenPicture> {
    LumpName::parse(name).ok().and_then(|name| pictures.get(name))
}

/// Whether `point` is on the row from `top` down `height`, wherever it is
/// across the screen.
fn row_hit(point: [f32; 2], top: f32, height: f32) -> bool {
    point[1] >= top && point[1] < top + height
}

/// Draws `picture` at `origin` and returns whether there was one.
fn append_picture(
    picture: Option<ScreenPicture>,
    origin: [f32; 2],
    output: &mut Vec<ScreenSprite>,
) -> bool {
    let Some(picture) = picture else {
        return false;
    };
    output.push(picture.sprite_at(origin, 1.0));
    true
}

/// Whether `point` is on the answer line of a menu message.
pub fn message_hit(point: [f32; 2]) -> bool {
    (96.0..224.0).contains(&point[0]) && (108.0..126.0).contains(&point[1])
}
