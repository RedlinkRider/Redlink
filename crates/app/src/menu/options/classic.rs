//! The original Options page's state, kept though no menu leads to it.

use redlink_definitions::menu_text::OPTION_ITEM_LABELS;
use redlink_render::ScreenSprite;
use redlink_ui::{ClassicOptionsContents, ClassicOptionsPage, Thermometer};
use winit::keyboard::KeyCode;

use super::super::DoomMenu;
use super::{OptionsMenu, SCREEN_BLOCKS};
use crate::screen::{ScreenFont, ScreenPictures};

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
const MOUSE_STEPS: u8 = 10;

/// The page's drawing and the state only it shows.
pub(super) struct ClassicOptions {
    page: ClassicOptionsPage,
    selected: usize,
    high_detail: bool,
}

impl ClassicOptions {
    pub(super) fn new(pictures: &ScreenPictures, font: ScreenFont) -> Self {
        let mut labels = OPTION_ITEM_LABELS.into_iter();
        let rows = ROWS.map(|row| {
            let (name, _) = row?;
            Some((name, labels.next().unwrap_or_default()))
        });
        Self {
            page: ClassicOptionsPage::new(pictures, font, rows),
            selected: 0,
            high_detail: true,
        }
    }

    /// The next selectable row after the selection, wrapping, whose hotkey
    /// passes `accept`.
    #[expect(dead_code, reason = "used by the retained original Options page")]
    fn next_row(
        &self,
        forward: bool,
        accept: impl Fn(KeyCode) -> bool,
    ) -> Option<usize> {
        let count = ROWS.len();
        (1..=count)
            .map(|step| {
                if forward {
                    (self.selected + step) % count
                } else {
                    (self.selected + count * 2 - step) % count
                }
            })
            .find(|&index| {
                ROWS.get(index)
                    .copied()
                    .flatten()
                    .is_some_and(|(_, hotkey)| accept(hotkey))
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

    pub(super) fn screen_size_slider(&self) -> Thermometer {
        let blocks = self
            .screen_blocks
            .clamp(*SCREEN_BLOCKS.start(), *SCREEN_BLOCKS.end());
        Thermometer {
            dot: blocks - SCREEN_BLOCKS.start(),
            steps: SCREEN_BLOCKS.end() - SCREEN_BLOCKS.start() + 1,
        }
    }

    pub(super) fn mouse_sensitivity_slider(&self) -> Thermometer {
        Thermometer {
            dot: self.mouse_sensitivity.min(MOUSE_STEPS - 1),
            steps: MOUSE_STEPS,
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
        let contents = ClassicOptionsContents {
            messages_on: options.messages_on,
            high_detail: options.classic.high_detail,
            screen_size: options.screen_size_slider(),
            mouse_sensitivity: options.mouse_sensitivity_slider(),
            selected: options.classic.selected,
        };
        options.classic.page.append_sprites(&contents, &self.skull, output);
    }
}
