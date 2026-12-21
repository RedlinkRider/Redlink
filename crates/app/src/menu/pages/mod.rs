//! What the menu pages draw, from plain values, and which row a point is on.

mod main_menu;

pub(super) use main_menu::{
    MainMenu, MainMenuContents, MainMenuItem, MenuMessage, MenuPage,
    picture_names,
};

use crate::screen::{ScreenFont, ScreenPicture, ScreenPictures};
use redlink_render::ScreenSprite;
use redlink_resources::LumpName;

/// Distance between the rows of a classic menu. Source: `LINEHEIGHT`.
pub(super) const ITEM_STEP: f32 = 16.0;
const SKULL_FRAME_SECONDS: f32 = 8.0 / 35.0;
/// Where the skull stands from the left end and top of the selected row.
const SKULL_OFFSET: [f32; 2] = [-32.0, -5.0];

/// The skull beside the selected row, which blinks its eyes. Source:
/// `M_Drawer`, `skullName`.
pub(super) struct SkullCursor {
    frames: [Option<ScreenPicture>; 2],
    frame: usize,
    elapsed: f32,
}

impl SkullCursor {
    pub(super) fn new(pictures: &ScreenPictures) -> Self {
        Self {
            frames: ["M_SKULL1", "M_SKULL2"]
                .map(|name| picture(pictures, name)),
            frame: 0,
            elapsed: 0.0,
        }
    }

    pub(super) fn advance(&mut self, elapsed: f32) {
        self.elapsed += elapsed.max(0.0);
        while self.elapsed >= SKULL_FRAME_SECONDS {
            self.elapsed -= SKULL_FRAME_SECONDS;
            self.frame = (self.frame + 1) % self.frames.len();
        }
    }

    /// Draws the skull beside row `selected` of the menu at `origin`, or `>`
    /// without its picture.
    pub(super) fn draw(
        &self,
        page: &mut Page<'_>,
        origin: [f32; 2],
        selected: usize,
    ) {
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
}

impl Label {
    fn new(
        pictures: &ScreenPictures,
        name: &str,
        text: impl Into<String>,
    ) -> Self {
        Self { picture: picture(pictures, name), text: text.into() }
    }

    fn draw(&self, page: &mut Page<'_>, origin: [f32; 2]) {
        if !page.picture(self.picture, origin) {
            page.text(&self.text, origin);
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
pub(super) struct Page<'a> {
    font: &'a ScreenFont,
    output: &'a mut Vec<ScreenSprite>,
    text: Vec<ScreenSprite>,
}

impl<'a> Page<'a> {
    pub(super) const fn new(
        font: &'a ScreenFont,
        output: &'a mut Vec<ScreenSprite>,
    ) -> Self {
        Self { font, output, text: Vec::new() }
    }

    /// Draws `picture` and returns whether there was one.
    pub(super) fn picture(
        &mut self,
        picture: Option<ScreenPicture>,
        origin: [f32; 2],
    ) -> bool {
        append_picture(picture, origin, self.output)
    }

    pub(super) const fn output(&mut self) -> &mut Vec<ScreenSprite> {
        self.output
    }

    pub(super) fn text(&mut self, text: &str, position: [f32; 2]) {
        self.text.extend(self.font.layout(text, position));
    }

    pub(super) fn finish(self) {
        self.output.extend(self.text);
    }
}

fn picture(pictures: &ScreenPictures, name: &str) -> Option<ScreenPicture> {
    LumpName::parse(name).ok().and_then(|name| pictures.get(name))
}

/// Whether `point` is on the row from `top` down `height`, wherever it is
/// across the screen.
pub(super) fn row_hit(point: [f32; 2], top: f32, height: f32) -> bool {
    point[1] >= top && point[1] < top + height
}

/// Draws `picture` at `origin` and returns whether there was one.
pub(super) fn append_picture(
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
pub(super) fn message_hit(point: [f32; 2]) -> bool {
    (96.0..224.0).contains(&point[0]) && (108.0..126.0).contains(&point[1])
}
