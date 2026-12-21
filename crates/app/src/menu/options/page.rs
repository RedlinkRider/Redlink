//! Draws an Options page from plain rows and tells which row, or which part
//! of the scrollbar, a point is on.

use redlink_render::{ScreenShade, ScreenSprite};
use redlink_resources::LumpName;
use redlink_ui::{
    ScreenFont, ScreenPicture, ScreenPictures, ScreenUi, ScreenUiId,
    append_picture, row_hit,
};

const LIST_LEFT: f32 = 68.0;
const LIST_RIGHT: f32 = 263.0;
const VALUE_RIGHT: f32 = 249.0;
const WIDE_LABEL_LEFT: f32 = 32.0;
const WIDE_VALUE_RIGHT: f32 = 280.0;
const LIST_TOP: f32 = 25.0;
const ROW_STEP: f32 = 7.0;
const VISIBLE_ROWS: usize = 22;
const VISIBLE_ROWS_ABOVE_NOTICE: usize = 19;
/// How far a heading stands out to the left of its rows.
const HEADING_OUTDENT: f32 = 12.0;
/// How far the pointer stands out to the left of the rows.
const POINTER_GAP: f32 = 12.0;
const SCREEN_HEIGHT: u16 = 200;
const DESCRIPTION_WIDTH: f32 = 272.0;
const DESCRIPTION_BOTTOM: f32 = 184.0;
const DESCRIPTION_LINE_STEP: f32 = 8.0;
const TITLE_CENTER: [f32; 2] = [160.0, 5.0];
const TITLE_PICTURE: &str = "M_OPTTTL";
const SCROLLBAR_TRACK: &str = "DOORTRAK";
const SCROLLBAR_THUMB: &str = "M_THERMO";
const SELECTED_SHADE: ScreenShade = ScreenShade::GoldTranslation;

/// How the rows of an Options page share its width and height.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionsLayout {
    Narrow,
    /// The rows need the whole page width.
    Wide,
    /// Wide, with fewer rows to leave room for a notice under them.
    WideWithNotice,
}

impl OptionsLayout {
    /// How many rows fit on the page.
    pub const fn visible_rows(self) -> usize {
        match self {
            Self::Narrow | Self::Wide => VISIBLE_ROWS,
            Self::WideWithNotice => VISIBLE_ROWS_ABOVE_NOTICE,
        }
    }

    /// Where the label of visible row `row` starts.
    pub fn row_position(self, row: usize) -> [f32; 2] {
        [self.columns()[0], row_y(row)]
    }

    /// The visible row under `point`, whether or not the page fills it.
    pub fn row_at(self, point: [f32; 2]) -> Option<usize> {
        let [label_x, value_x] = self.columns();
        let right = match self {
            Self::Narrow => LIST_RIGHT,
            Self::Wide | Self::WideWithNotice => value_x + 12.0,
        };
        if !(label_x - POINTER_GAP..right).contains(&point[0]) {
            return None;
        }
        (0..self.visible_rows())
            .find(|&row| row_hit(point, row_y(row), ROW_STEP))
    }

    /// The left edge of the labels and the right edge of the values.
    const fn columns(self) -> [f32; 2] {
        match self {
            Self::Narrow => [LIST_LEFT, VALUE_RIGHT],
            Self::Wide | Self::WideWithNotice => {
                [WIDE_LABEL_LEFT, WIDE_VALUE_RIGHT]
            }
        }
    }
}

/// One row of an Options page.
pub struct OptionsRow<'a> {
    pub label: &'a str,
    /// What the right column shows; may be empty.
    pub value: String,
    /// Whether the row names the rows under it.
    pub heading: bool,
}

/// What an Options page shows.
pub struct OptionsContents<'a> {
    pub title: &'a str,
    /// Whether the WAD's Options picture replaces the title.
    pub title_picture: bool,
    pub layout: OptionsLayout,
    /// The rows in view, at most [`OptionsLayout::visible_rows`].
    pub rows: Vec<OptionsRow<'a>>,
    /// The selected row, counted from the first in view.
    pub selected: usize,
    /// How many rows are above the first in view.
    pub scroll: usize,
    /// The largest `scroll`; 0 when every row fits.
    pub max_scroll: usize,
    /// Text under the rows; may be empty.
    pub description: &'a str,
}

/// An Options page's pictures and text.
pub struct OptionsPage {
    title: Option<ScreenPicture>,
    background: Option<ScreenPicture>,
    scrollbar_track: Option<ScreenPicture>,
    scrollbar_thumb: Option<ScreenPicture>,
    font: ScreenFont,
    ui: ScreenUi,
    text_scale: f32,
    title_id: ScreenUiId,
    pointer_id: ScreenUiId,
    row_ids: [(ScreenUiId, ScreenUiId); VISIBLE_ROWS],
    description: String,
    /// `description`, wrapped to the page.
    description_lines: Vec<String>,
    description_ids: Vec<ScreenUiId>,
}

impl OptionsPage {
    pub fn new(pictures: &ScreenPictures, font: ScreenFont) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let text_scale = ROW_STEP / (font.cap_height().max(1.0) + 1.0);
        let mut ui = ScreenUi::new(font.clone());
        ui.set_scale([text_scale; 2]);
        let text_position = |[x, y]: [f32; 2]| [x / text_scale, y / text_scale];
        let title_id = ui.add_centered("", text_position(TITLE_CENTER));
        let pointer_id =
            ui.add(">", text_position([LIST_LEFT - POINTER_GAP, LIST_TOP]));
        ui.set_text_shade(pointer_id, SELECTED_SHADE);
        let row_ids = std::array::from_fn(|row| {
            let y = row_y(row);
            (
                ui.add("", text_position([LIST_LEFT, y])),
                ui.add_right_aligned("", text_position([VALUE_RIGHT, y])),
            )
        });
        Self {
            title: picture(TITLE_PICTURE),
            background: pictures.border_picture(),
            scrollbar_track: picture(SCROLLBAR_TRACK),
            scrollbar_thumb: picture(SCROLLBAR_THUMB),
            font,
            ui,
            text_scale,
            title_id,
            pointer_id,
            row_ids,
            description: String::new(),
            description_lines: Vec::new(),
            description_ids: Vec::new(),
        }
    }

    pub fn append_sprites(
        &mut self,
        contents: &OptionsContents<'_>,
        viewport_width: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        self.append_background(viewport_width, output);
        self.show_title(contents, output);
        self.show_rows(contents);
        self.show_description(contents.description);
        self.show_pointer(contents);
        self.ui.append_sprites(output);
        self.append_scrollbar(contents, viewport_width, output);
    }

    /// The scroll position that puts the scrollbar's thumb at `point`, or
    /// `None` when the point is not on the scrollbar.
    pub fn scroll_at(
        &self,
        point: [f32; 2],
        max_scroll: usize,
        viewport_width: f32,
    ) -> Option<usize> {
        let thumb = self.thumb(max_scroll, viewport_width)?;
        let right = scrollbar_right(viewport_width);
        if !(right - f32::from(thumb.width)..right).contains(&point[0])
            || !row_hit(point, 0.0, f32::from(SCREEN_HEIGHT))
        {
            return None;
        }
        let travel = f32::from((SCREEN_HEIGHT - thumb.height).max(1));
        let progress = ((point[1] - f32::from(thumb.height) * 0.5) / travel)
            .clamp(0.0, 1.0);
        Some((progress * max_scroll as f32).round() as usize)
    }

    fn append_background(
        &self,
        viewport_width: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        let Some(flat) = self.background else { return };
        let width = f32::from(flat.width.max(1));
        let height = f32::from(flat.height.max(1));
        let left = -(viewport_width - 320.0) * 0.5;
        let columns = (viewport_width / width).ceil() as usize;
        let rows = (240.0 / height).ceil() as usize;
        for row in 0..rows {
            for column in 0..columns {
                append_picture(
                    Some(flat),
                    [left + column as f32 * width, row as f32 * height],
                    output,
                );
            }
        }
    }

    fn show_title(
        &mut self,
        contents: &OptionsContents<'_>,
        output: &mut Vec<ScreenSprite>,
    ) {
        let picture = self.title.filter(|_| contents.title_picture);
        if let Some(picture) = picture {
            let origin = [
                TITLE_CENTER[0] - f32::from(picture.width) * 0.5
                    + f32::from(picture.offset[0]),
                TITLE_CENTER[1] + f32::from(picture.offset[1]),
            ];
            append_picture(Some(picture), origin, output);
        }
        self.ui.set_text(self.title_id, contents.title);
        self.ui.set_visible(self.title_id, picture.is_none());
    }

    fn show_rows(&mut self, contents: &OptionsContents<'_>) {
        let [label_x, value_x] = contents.layout.columns();
        for (row, (label, value)) in self.row_ids.into_iter().enumerate() {
            let shown = contents.rows.get(row);
            let left = if shown.is_some_and(|row| row.heading) {
                label_x - HEADING_OUTDENT
            } else {
                label_x
            };
            let shade = if row == contents.selected {
                SELECTED_SHADE
            } else {
                ScreenShade::Plain
            };
            let label_position = self.ui_position([left, row_y(row)]);
            let value_position = self.ui_position([value_x, row_y(row)]);
            let text = shown.map_or("", |row| row.value.as_str());
            let ui = &mut self.ui;
            ui.set_position(label, label_position);
            ui.set_position(value, value_position);
            ui.set_text_shade(label, shade);
            ui.set_text_shade(value, shade);
            ui.set_visible(label, shown.is_some());
            ui.set_text(label, shown.map_or("", |row| row.label));
            ui.set_visible(value, !text.is_empty());
            ui.set_text(value, text);
        }
    }

    fn show_description(&mut self, description: &str) {
        if self.description != description {
            description.clone_into(&mut self.description);
            self.description_lines =
                self.font.wrap(description, DESCRIPTION_WIDTH);
        }
        while self.description_ids.len() < self.description_lines.len() {
            self.description_ids.push(self.ui.add_centered("", [0.0; 2]));
        }
        let top = DESCRIPTION_BOTTOM
            - self.description_lines.len() as f32 * DESCRIPTION_LINE_STEP;
        for (row, &id) in self.description_ids.iter().enumerate() {
            let text =
                self.description_lines.get(row).map_or("", String::as_str);
            let y = top + row as f32 * DESCRIPTION_LINE_STEP;
            let position = self.ui_position([160.0, y]);
            self.ui.set_text(id, text);
            self.ui.set_position(id, position);
            self.ui.set_visible(id, !text.is_empty());
        }
    }

    fn show_pointer(&mut self, contents: &OptionsContents<'_>) {
        let [label_x, y] = contents.layout.row_position(contents.selected);
        let position = self.ui_position([label_x - POINTER_GAP, y]);
        self.ui.set_visible(self.pointer_id, !contents.rows.is_empty());
        self.ui.set_position(self.pointer_id, position);
    }

    fn append_scrollbar(
        &self,
        contents: &OptionsContents<'_>,
        viewport_width: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        let last = contents.max_scroll;
        let Some(thumb) = self.thumb(last, viewport_width) else { return };
        let left = scrollbar_right(viewport_width) - f32::from(thumb.width);
        if let Some(track) = self.scrollbar_track.filter(|picture| {
            picture.width > 0 && (1..=SCREEN_HEIGHT).contains(&picture.height)
        }) {
            for y in (0..SCREEN_HEIGHT).step_by(usize::from(track.height)) {
                output.push(ScreenSprite {
                    image: track.image,
                    position: [left, f32::from(y)],
                    scale: [1.0, 1.0],
                    shade: ScreenShade::Plain,
                    framed: false,
                });
            }
        }
        let progress = contents.scroll.min(last) as f32 / last as f32;
        let y = (f32::from(SCREEN_HEIGHT - thumb.height) * progress).round();
        append_picture(
            Some(thumb),
            [left + f32::from(thumb.offset[0]), y + f32::from(thumb.offset[1])],
            output,
        );
    }

    /// The scrollbar's thumb, when there is something to scroll and the
    /// picture fits the screen.
    fn thumb(
        &self,
        max_scroll: usize,
        viewport_width: f32,
    ) -> Option<ScreenPicture> {
        self.scrollbar_thumb.filter(|picture| {
            max_scroll > 0
                && picture.width > 0
                && f32::from(picture.width) <= viewport_width
                && (1..=SCREEN_HEIGHT).contains(&picture.height)
        })
    }

    /// A page position in the units of the scaled text.
    fn ui_position(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [x / self.text_scale, y / self.text_scale]
    }
}

fn row_y(row: usize) -> f32 {
    LIST_TOP + row as f32 * ROW_STEP
}

fn scrollbar_right(viewport_width: f32) -> f32 {
    (viewport_width + 320.0) * 0.5
}

#[cfg(test)]
mod tests;
