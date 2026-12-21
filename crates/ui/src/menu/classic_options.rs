//! Draws the original Options page.

use super::{ITEM_STEP, Label, Page, SkullCursor, append_picture, picture};
use crate::{ScreenFont, ScreenPicture, ScreenPictures};
use redlink_render::ScreenSprite;

const LEFT: f32 = 60.0;
const TOP: f32 = 37.0;
const TITLE: [f32; 2] = [108.0, 15.0];
const MESSAGES_VALUE_X: f32 = LEFT + 120.0;
const DETAIL_VALUE_X: f32 = LEFT + 175.0;
const MESSAGES: usize = 1;
const DETAIL: usize = 2;
const SCREEN_SIZE: usize = 3;
const MOUSE_SENSITIVITY: usize = 5;

/// The picture and fallback label of each row of the original Options page.
/// The empty rows hold the sliders. Source: `OptionsMenu`.
pub type ClassicOptionsRows<'a> = [Option<(&'a str, &'a str)>; 8];

/// A slider's dot position and its number of steps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Thermometer {
    pub dot: u8,
    pub steps: u8,
}

/// What the original Options page shows.
pub struct ClassicOptionsContents {
    pub messages_on: bool,
    pub high_detail: bool,
    pub screen_size: Thermometer,
    pub mouse_sensitivity: Thermometer,
    pub selected: usize,
}

/// The original Options page's pictures and fallback labels.
pub struct ClassicOptionsPage {
    font: ScreenFont,
    title: Option<ScreenPicture>,
    rows: [Option<Label>; 8],
    messages_values: [Option<ScreenPicture>; 2],
    detail_values: [Option<ScreenPicture>; 2],
    /// The left end, middle, right end and dot.
    thermometer: Option<[ScreenPicture; 4]>,
}

impl ClassicOptionsPage {
    pub fn new(
        pictures: &ScreenPictures,
        font: ScreenFont,
        rows: ClassicOptionsRows<'_>,
    ) -> Self {
        let picture = |name| picture(pictures, name);
        Self {
            font,
            title: picture("M_OPTTTL"),
            rows: rows.map(|row| {
                let (name, label) = row?;
                Some(Label::new(pictures, name, label))
            }),
            messages_values: [picture("M_MSGOFF"), picture("M_MSGON")],
            detail_values: [picture("M_GDLOW"), picture("M_GDHIGH")],
            thermometer: ["M_THERML", "M_THERMM", "M_THERMR", "M_THERMO"]
                .map(picture)
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .and_then(|pictures| pictures.try_into().ok()),
        }
    }

    pub fn append_sprites(
        &self,
        contents: &ClassicOptionsContents,
        skull: &SkullCursor,
        output: &mut Vec<ScreenSprite>,
    ) {
        let mut page = Page::new(&self.font, output);
        page.picture(self.title, TITLE);
        let mut texts = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            let Some(row) = row else { continue };
            let origin = [LEFT, option_y(index)];
            if !page.picture(row.picture, origin) {
                texts.push((self.fallback(index, &row.text, contents), origin));
            }
        }
        let messages = self
            .messages_values
            .get(usize::from(contents.messages_on))
            .copied()
            .flatten();
        page.picture(messages, [MESSAGES_VALUE_X, option_y(MESSAGES)]);
        let detail = self
            .detail_values
            .get(usize::from(contents.high_detail))
            .copied()
            .flatten();
        page.picture(detail, [DETAIL_VALUE_X, option_y(DETAIL)]);
        if let Some(pictures) = self.thermometer {
            for (row, slider) in [
                (SCREEN_SIZE, contents.screen_size),
                (MOUSE_SENSITIVITY, contents.mouse_sensitivity),
            ] {
                let y = option_y(row + 1);
                append_thermometer(pictures, y, slider, page.output);
            }
        }
        skull.draw(&mut page, [LEFT, TOP], contents.selected);
        for (text, origin) in texts {
            page.text(&text, origin);
        }
        page.finish();
    }

    /// The text of a row without its picture, with its value.
    fn fallback(
        &self,
        row: usize,
        label: &str,
        contents: &ClassicOptionsContents,
    ) -> String {
        let value = match row {
            MESSAGES if contents.messages_on => "ON".to_owned(),
            MESSAGES => "OFF".to_owned(),
            DETAIL if contents.high_detail => "HIGH".to_owned(),
            DETAIL => "LOW".to_owned(),
            SCREEN_SIZE if self.thermometer.is_none() => {
                contents.screen_size.dot.to_string()
            }
            MOUSE_SENSITIVITY if self.thermometer.is_none() => {
                contents.mouse_sensitivity.dot.to_string()
            }
            _ => return label.to_owned(),
        };
        format!("{label}: {value}")
    }
}

/// A slider: its ends, a middle piece per step, and the dot over the step.
/// Source: `M_DrawThermo`.
fn append_thermometer(
    [left, middle, right, dot]: [ScreenPicture; 4],
    y: f32,
    slider: Thermometer,
    output: &mut Vec<ScreenSprite>,
) {
    let step_x = |step: u8| LEFT + 8.0 + f32::from(step) * 8.0;
    append_picture(Some(left), [LEFT, y], output);
    for step in 0..slider.steps {
        append_picture(Some(middle), [step_x(step), y], output);
    }
    append_picture(Some(right), [step_x(slider.steps), y], output);
    append_picture(Some(dot), [step_x(slider.dot), y], output);
}

fn option_y(row: usize) -> f32 {
    TOP + row as f32 * ITEM_STEP
}
