//! The original Options page, kept though no menu leads to it.

use redlink_definitions::menu_text::OPTION_ITEM_LABELS;
use redlink_render::ScreenSprite;
use redlink_resources::LumpName;
use winit::keyboard::KeyCode;

use super::super::DoomMenu;
use super::super::pages::{ITEM_STEP, Page, append_picture};
use super::{OptionsMenu, SCREEN_BLOCKS, SCROLLBAR_THUMB};
use crate::screen::{ScreenPicture, ScreenPictures};

/// Each row's picture and hotkey; the empty rows hold the classic sliders.
const ROWS: [Option<(&str, KeyCode)>; 8] = [
    Some(("M_ENDGAM", KeyCode::KeyE)),
    Some(("M_MESSG", KeyCode::KeyM)),
    Some(("M_DETAIL", KeyCode::KeyG)),
    Some(("M_SCRNSZ", KeyCode::KeyS)),
    None,
    Some(("M_MSENS", KeyCode::KeyM)),
    None,
    Some(("M_SVOL", KeyCode::KeyS)),
];
const MESSAGES: usize = 1;
const DETAIL: usize = 2;
pub(super) const SCREEN_SIZE: usize = 3;
pub(super) const MOUSE_SENSITIVITY: usize = 5;
const MOUSE_STEPS: u8 = 10;
const THERMOMETER_NAMES: [&str; 4] =
    ["M_THERML", "M_THERMM", "M_THERMR", SCROLLBAR_THUMB];
const LEFT: f32 = 60.0;
const TOP: f32 = 37.0;
const TITLE: [f32; 2] = [108.0, 15.0];
const MESSAGES_VALUE_X: f32 = LEFT + 120.0;
const DETAIL_VALUE_X: f32 = LEFT + 175.0;

/// One selectable row, with its picture or fallback label.
struct OptionRow {
    #[expect(dead_code, reason = "used by the retained original Options page")]
    hotkey: KeyCode,
    picture: Option<ScreenPicture>,
    label: &'static str,
}

/// The page's pictures and the state only it shows.
pub(super) struct ClassicOptions {
    rows: [Option<OptionRow>; 8],
    messages_values: [Option<ScreenPicture>; 2],
    detail_values: [Option<ScreenPicture>; 2],
    /// The left end, middle, right end and dot.
    thermometer: Option<[ScreenPicture; 4]>,
    selected: usize,
    high_detail: bool,
}

impl ClassicOptions {
    pub(super) fn new(pictures: &ScreenPictures) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let mut labels = OPTION_ITEM_LABELS.into_iter();
        let rows = ROWS.map(|row| {
            let (name, hotkey) = row?;
            let label = labels.next().unwrap_or_default();
            Some(OptionRow { hotkey, picture: picture(name), label })
        });
        Self {
            rows,
            messages_values: [picture("M_MSGOFF"), picture("M_MSGON")],
            detail_values: [picture("M_GDLOW"), picture("M_GDHIGH")],
            thermometer: THERMOMETER_NAMES
                .map(picture)
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .and_then(|pictures| pictures.try_into().ok()),
            selected: 0,
            high_detail: true,
        }
    }

    fn rows(&self) -> impl Iterator<Item = (usize, &OptionRow)> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| Some((index, row.as_ref()?)))
    }

    /// The next selectable row after the selection, wrapping, that passes
    /// `accept`.
    #[expect(dead_code, reason = "used by the retained original Options page")]
    fn next_row(
        &self,
        forward: bool,
        accept: impl Fn(&OptionRow) -> bool,
    ) -> Option<usize> {
        let count = self.rows.len();
        (1..=count)
            .map(|step| {
                if forward {
                    (self.selected + step) % count
                } else {
                    (self.selected + count * 2 - step) % count
                }
            })
            .find(|&index| {
                self.rows
                    .get(index)
                    .and_then(Option::as_ref)
                    .is_some_and(&accept)
            })
    }
}

impl OptionsMenu {
    /// Switches between high and low detail and returns whether it is now
    /// high. Source: `M_ChangeDetail`.
    pub(in crate::menu) const fn toggle_detail(&mut self) -> bool {
        self.classic.high_detail = !self.classic.high_detail;
        self.classic.high_detail
    }

    /// The slider's dot position and its number of steps.
    pub(super) fn slider(&self, row: usize) -> (u8, u8) {
        if row == SCREEN_SIZE {
            let blocks = self
                .screen_blocks
                .clamp(*SCREEN_BLOCKS.start(), *SCREEN_BLOCKS.end());
            (
                blocks - SCREEN_BLOCKS.start(),
                SCREEN_BLOCKS.end() - SCREEN_BLOCKS.start() + 1,
            )
        } else {
            (self.mouse_sensitivity.min(MOUSE_STEPS - 1), MOUSE_STEPS)
        }
    }
}

impl DoomMenu {
    #[cfg_attr(
        not(all(test, feature = "devtools")),
        expect(dead_code, reason = "retained original Doom Options page")
    )]
    pub(in crate::menu) fn append_classic_options_sprites(
        &self,
        output: &mut Vec<ScreenSprite>,
    ) {
        let options = &self.options;
        let classic = &options.classic;
        let mut page = Page::new(&options.font, output);
        page.picture(options.title, TITLE);
        let mut texts = Vec::new();
        for (index, row) in classic.rows() {
            let origin = [LEFT, option_y(index)];
            if page.picture(row.picture, origin) {
                continue;
            }
            let label = match index {
                MESSAGES => {
                    fallback_value(row.label, options.messages_on, "ON", "OFF")
                }
                DETAIL => fallback_value(
                    row.label,
                    classic.high_detail,
                    "HIGH",
                    "LOW",
                ),
                SCREEN_SIZE | MOUSE_SENSITIVITY
                    if classic.thermometer.is_none() =>
                {
                    let (value, _) = options.slider(index);
                    format!("{}: {value}", row.label)
                }
                _ => row.label.to_owned(),
            };
            texts.push((label, origin));
        }
        let messages = classic
            .messages_values
            .get(usize::from(options.messages_on))
            .copied()
            .flatten();
        page.picture(messages, [MESSAGES_VALUE_X, option_y(MESSAGES)]);
        let detail = classic
            .detail_values
            .get(usize::from(classic.high_detail))
            .copied()
            .flatten();
        page.picture(detail, [DETAIL_VALUE_X, option_y(DETAIL)]);
        if let Some(pictures) = classic.thermometer {
            for row in [SCREEN_SIZE, MOUSE_SENSITIVITY] {
                let (dot, steps) = options.slider(row);
                append_thermometer(
                    pictures,
                    option_y(row + 1),
                    dot,
                    steps,
                    page.output(),
                );
            }
        }
        self.skull.draw(&mut page, [LEFT, TOP], classic.selected);
        for (text, origin) in texts {
            page.text(&text, origin);
        }
        page.finish();
    }
}

/// A slider: its ends, a middle piece per step, and the dot over the step.
/// Source: `M_DrawThermo`.
fn append_thermometer(
    [left, middle, right, dot]: [ScreenPicture; 4],
    y: f32,
    position: u8,
    steps: u8,
    output: &mut Vec<ScreenSprite>,
) {
    let step_x = |step: u8| LEFT + 8.0 + f32::from(step) * 8.0;
    append_picture(Some(left), [LEFT, y], output);
    for step in 0..steps {
        append_picture(Some(middle), [step_x(step), y], output);
    }
    append_picture(Some(right), [step_x(steps), y], output);
    append_picture(Some(dot), [step_x(position), y], output);
}

fn option_y(row: usize) -> f32 {
    TOP + row as f32 * ITEM_STEP
}

fn fallback_value(label: &str, on: bool, yes: &str, no: &str) -> String {
    format!("{label}: {}", if on { yes } else { no })
}
