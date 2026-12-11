//! The classic Options page. Source: `OptionsDef`, `M_DrawOptions`.

use redlink_definitions::menu_text::OPTION_ITEM_LABELS;
use redlink_render::ScreenSprite;
use redlink_resources::LumpName;
use winit::keyboard::KeyCode;

use super::layout::append_picture;
use super::{DoomMenu, DoomMenuPage, ITEM_STEP, MenuAction};
use crate::screen::{ScreenPicture, ScreenPictures};
use crate::ui::{ScreenUi, ScreenUiId};

/// Each row's picture and hotkey. Redlink's field-of-view control uses a
/// text fallback because the classic Options page has no matching patch.
const ROWS: [Option<(&str, KeyCode)>; 8] = [
    Some(("M_ENDGAM", KeyCode::KeyE)),
    Some(("M_MESSG", KeyCode::KeyM)),
    Some(("M_DETAIL", KeyCode::KeyG)),
    Some(("M_SCRNSZ", KeyCode::KeyS)),
    Some(("", KeyCode::KeyF)),
    Some(("M_MSENS", KeyCode::KeyM)),
    None,
    Some(("M_SVOL", KeyCode::KeyS)),
];
const END_GAME: usize = 0;
const MESSAGES: usize = 1;
const DETAIL: usize = 2;
const SCREEN_SIZE: usize = 3;
const FIELD_OF_VIEW: usize = 4;
const MOUSE_SENSITIVITY: usize = 5;
/// The screen sizes the slider spans, as view blocks.
const SCREEN_BLOCKS: std::ops::RangeInclusive<u8> = 3..=11;
const MOUSE_STEPS: u8 = 10;
const THERMOMETER_NAMES: [&str; 4] =
    ["M_THERML", "M_THERMM", "M_THERMR", "M_THERMO"];
const LEFT: f32 = 60.0;
const TOP: f32 = 37.0;
const TITLE: [f32; 2] = [108.0, 15.0];
const MESSAGES_VALUE_X: f32 = LEFT + 120.0;
const DETAIL_VALUE_X: f32 = LEFT + 175.0;

pub(super) const PICTURE_NAMES: [&str; 15] = [
    "M_OPTTTL", "M_ENDGAM", "M_MESSG", "M_DETAIL", "M_SCRNSZ", "M_MSENS",
    "M_SVOL", "M_MSGON", "M_MSGOFF", "M_GDHIGH", "M_GDLOW", "M_THERML",
    "M_THERMM", "M_THERMR", "M_THERMO",
];

/// One selectable row, with its picture or fallback label.
struct OptionRow {
    hotkey: KeyCode,
    picture: Option<ScreenPicture>,
    label: &'static str,
    label_id: ScreenUiId,
}

pub(super) struct OptionsMenu {
    title: Option<ScreenPicture>,
    rows: [Option<OptionRow>; 8],
    messages_values: [Option<ScreenPicture>; 2],
    detail_values: [Option<ScreenPicture>; 2],
    /// The left end, middle, right end and dot.
    thermometer: Option<[ScreenPicture; 4]>,
    selected: usize,
    pub(super) messages_on: bool,
    high_detail: bool,
    pub(super) screen_blocks: u8,
    pub(super) mouse_sensitivity: u8,
    pub(super) field_of_view_degrees: f32,
}

impl OptionsMenu {
    pub(super) fn new(
        pictures: &ScreenPictures,
        fallback: &mut ScreenUi,
    ) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let mut labels = OPTION_ITEM_LABELS.into_iter();
        let rows = ROWS.map(|row| {
            let label = labels.next().unwrap_or_default();
            let (name, hotkey) = row?;
            let label_id = fallback.add(label, [LEFT, TOP]);
            let _ = fallback.set_visible(label_id, false);
            Some(OptionRow { hotkey, picture: picture(name), label, label_id })
        });
        Self {
            title: picture("M_OPTTTL"),
            rows,
            messages_values: [picture("M_MSGOFF"), picture("M_MSGON")],
            detail_values: [picture("M_GDLOW"), picture("M_GDHIGH")],
            thermometer: THERMOMETER_NAMES
                .map(picture)
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .and_then(|pictures| pictures.try_into().ok()),
            selected: 0,
            messages_on: true,
            high_detail: true,
            screen_blocks: 10,
            mouse_sensitivity: 5,
            field_of_view_degrees:
                redlink_render::DEFAULT_FIELD_OF_VIEW_DEGREES,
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

impl DoomMenu {
    pub(super) fn open_options(&mut self) {
        self.options.selected = 0;
        self.page = DoomMenuPage::Options;
    }

    pub(super) fn options_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        let options = &mut self.options;
        let target = match key {
            KeyCode::Escape | KeyCode::Backspace => {
                self.page = DoomMenuPage::Main;
                return None;
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                return self.choose_option();
            }
            KeyCode::ArrowLeft => return self.slide_option(false),
            KeyCode::ArrowRight => return self.slide_option(true),
            KeyCode::ArrowUp => options.next_row(false, |_| true),
            KeyCode::ArrowDown => options.next_row(true, |_| true),
            // A letter moves to the next row it names without activating
            // it, as the original's hotkeys do. Source: `M_Responder`.
            other => options.next_row(true, |row| row.hotkey == other),
        };
        if let Some(row) = target {
            options.selected = row;
        }
        None
    }

    pub(super) fn option_at(&self, point: [f32; 2]) -> Option<usize> {
        self.options.rows().find_map(|(index, row)| {
            let height =
                row.picture.map_or(8.0, |picture| f32::from(picture.height));
            super::layout::row_hit(point, option_y(index), height)
                .then_some(index)
        })
    }

    pub(super) fn select_option(&mut self, row: usize) {
        self.options.selected = row;
    }

    /// Activates the selected row. Sound Volume waits for sound and stays
    /// inert.
    pub(super) fn choose_option(&mut self) -> Option<MenuAction> {
        match self.options.selected {
            END_GAME => {
                self.open_end_game();
                None
            }
            MESSAGES => Some(MenuAction::ToggleMessages),
            DETAIL => Some(MenuAction::ChangeDetail {
                high: self.options.toggle_detail(),
            }),
            SCREEN_SIZE | FIELD_OF_VIEW | MOUSE_SENSITIVITY => {
                self.slide_option(true)
            }
            _ => None,
        }
    }

    /// Moves the selected slider one step; Enter steps right. Source:
    /// `M_SizeDisplay`, `M_ChangeSensitivity`.
    fn slide_option(&mut self, right: bool) -> Option<MenuAction> {
        match self.options.selected {
            SCREEN_SIZE => Some(MenuAction::ChangeScreenSize { larger: right }),
            MOUSE_SENSITIVITY => {
                Some(MenuAction::ChangeMouseSensitivity { faster: right })
            }
            FIELD_OF_VIEW => {
                Some(MenuAction::ChangeFieldOfView { wider: right })
            }
            _ => None,
        }
    }

    pub(super) fn append_options_sprites(
        &mut self,
        output: &mut Vec<ScreenSprite>,
    ) {
        self.hide_main_fallback();
        let options = &self.options;
        append_picture(options.title, TITLE, output);
        for (index, row) in options.rows() {
            let origin = [LEFT, option_y(index)];
            let drawn = append_picture(row.picture, origin, output);
            let label = match index {
                MESSAGES => {
                    fallback_value(row.label, options.messages_on, "ON", "OFF")
                }
                DETAIL => fallback_value(
                    row.label,
                    options.high_detail,
                    "HIGH",
                    "LOW",
                ),
                FIELD_OF_VIEW => format!(
                    "{}: {:.0}",
                    row.label, options.field_of_view_degrees
                ),
                SCREEN_SIZE | MOUSE_SENSITIVITY
                    if options.thermometer.is_none() =>
                {
                    let (value, _) = options.slider(index);
                    format!("{}: {value}", row.label)
                }
                _ => row.label.to_owned(),
            };
            let _ = self.fallback.set_text(row.label_id, &label);
            let _ = self.fallback.set_position(row.label_id, origin);
            let _ = self.fallback.set_visible(row.label_id, !drawn);
        }
        let messages = options
            .messages_values
            .get(usize::from(options.messages_on))
            .copied()
            .flatten();
        append_picture(
            messages,
            [MESSAGES_VALUE_X, option_y(MESSAGES)],
            output,
        );
        let detail = options
            .detail_values
            .get(usize::from(options.high_detail))
            .copied()
            .flatten();
        append_picture(detail, [DETAIL_VALUE_X, option_y(DETAIL)], output);
        if let Some(pictures) = options.thermometer {
            for row in [SCREEN_SIZE, MOUSE_SENSITIVITY] {
                let (dot, steps) = options.slider(row);
                append_thermometer(
                    pictures,
                    option_y(row + 1),
                    dot,
                    steps,
                    output,
                );
            }
        }
        let selected = options.selected;
        self.append_selection_cursor(
            LEFT,
            TOP,
            selected,
            self.cursor_id,
            output,
        );
        self.fallback.append_sprites(output);
        let _ = self.fallback.set_visible(self.cursor_id, false);
        let ids: Vec<_> =
            self.options.rows().map(|(_, row)| row.label_id).collect();
        for id in ids {
            let _ = self.fallback.set_visible(id, false);
        }
    }
}

impl OptionsMenu {
    /// Switches between high and low detail and returns whether it is now
    /// high. Source: `M_ChangeDetail`.
    pub(super) const fn toggle_detail(&mut self) -> bool {
        self.high_detail = !self.high_detail;
        self.high_detail
    }

    /// The slider's dot position and its number of steps.
    fn slider(&self, row: usize) -> (u8, u8) {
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

/// The view size one slider step from `blocks`, kept within the slider.
pub(crate) fn next_screen_blocks(blocks: u8, larger: bool) -> u8 {
    let step = if larger {
        blocks.saturating_add(1)
    } else {
        blocks.saturating_sub(1)
    };
    step.clamp(*SCREEN_BLOCKS.start(), *SCREEN_BLOCKS.end())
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

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::{DETAIL, FIELD_OF_VIEW, MESSAGES};

    fn menu() -> DoomMenu {
        let pictures = ScreenPictures::default();
        DoomMenu::new(
            &pictures,
            pictures.font(),
            vec![1],
            MapNamingScheme::Episodes,
        )
    }

    #[test]
    fn the_cursor_skips_the_slider_rows_and_hotkeys_only_move_it() {
        let mut menu = menu();
        menu.key(KeyCode::KeyO);
        assert_eq!(menu.page, DoomMenuPage::Options);
        for _ in 0..4 {
            menu.key(KeyCode::ArrowDown);
        }
        assert_eq!(menu.options.selected, FIELD_OF_VIEW);
        menu.key(KeyCode::ArrowUp);
        menu.key(KeyCode::ArrowUp);
        assert_eq!(menu.options.selected, 2);
        assert_eq!(menu.key(KeyCode::KeyM), None);
        assert_eq!(menu.options.selected, 5);
        menu.key(KeyCode::KeyM);
        assert_eq!(menu.options.selected, MESSAGES);
        assert_eq!(menu.key(KeyCode::Enter), Some(MenuAction::ToggleMessages));
    }

    #[test]
    fn sliders_step_with_the_arrows_and_enter_steps_right() {
        let mut menu = menu();
        menu.key(KeyCode::KeyO);
        menu.key(KeyCode::KeyS);
        assert_eq!(
            menu.key(KeyCode::ArrowLeft),
            Some(MenuAction::ChangeScreenSize { larger: false })
        );
        menu.key(KeyCode::ArrowDown);
        menu.key(KeyCode::ArrowDown);
        assert_eq!(
            menu.key(KeyCode::Enter),
            Some(MenuAction::ChangeMouseSensitivity { faster: true })
        );
        assert_eq!(super::next_screen_blocks(12, false), 11);
        assert_eq!(super::next_screen_blocks(11, true), 11);
        assert_eq!(super::next_screen_blocks(2, true), 3);
        menu.options.screen_blocks = 12;
        menu.options.mouse_sensitivity = 9;
        assert_eq!(menu.options.slider(super::SCREEN_SIZE), (8, 9));
        assert_eq!(menu.options.slider(super::MOUSE_SENSITIVITY), (9, 10));
    }

    #[test]
    fn field_of_view_steps_in_both_directions() {
        let mut menu = menu();
        menu.key(KeyCode::KeyO);
        for _ in 0..4 {
            menu.key(KeyCode::ArrowDown);
        }
        assert_eq!(
            menu.key(KeyCode::ArrowRight),
            Some(MenuAction::ChangeFieldOfView { wider: true })
        );
        assert_eq!(
            menu.key(KeyCode::ArrowLeft),
            Some(MenuAction::ChangeFieldOfView { wider: false })
        );
    }

    #[test]
    fn detail_toggles_and_escape_returns_to_the_main_menu() {
        let mut menu = menu();
        menu.key(KeyCode::KeyO);
        menu.key(KeyCode::KeyG);
        assert_eq!(menu.options.selected, DETAIL);
        assert_eq!(
            menu.key(KeyCode::Enter),
            Some(MenuAction::ChangeDetail { high: false })
        );
        menu.key(KeyCode::Escape);
        assert_eq!(menu.page, DoomMenuPage::Main);
    }
}
