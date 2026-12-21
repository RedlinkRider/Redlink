//! Connects the developer menu of `redlink-ui` to the app's keys and menu
//! actions.

use redlink_render::ScreenSprite;
use redlink_ui::{DebugMenu as Presentation, DebugMenuInput};
use winit::keyboard::KeyCode;

use crate::screen::{ScreenFont, ScreenPictures};
use crate::settings::TextOption;

use super::{CompatibilityOption, MenuAction};

pub(super) struct DebugMenu(Presentation);

impl DebugMenu {
    pub(super) fn new(
        font: ScreenFont,
        pictures: &ScreenPictures,
        screen_width: f32,
    ) -> Self {
        Self(Presentation::new(font, pictures, screen_width))
    }

    pub(super) fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        let input = match key {
            KeyCode::ArrowUp => DebugMenuInput::Previous,
            KeyCode::ArrowDown => DebugMenuInput::Next,
            KeyCode::ArrowLeft => DebugMenuInput::Left,
            KeyCode::ArrowRight => DebugMenuInput::Right,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                DebugMenuInput::Activate
            }
            _ => return None,
        };
        self.0.input(input).map(Into::into)
    }

    pub(super) fn cursor_moved(&mut self, point: [f32; 2]) {
        self.0.cursor_moved(point);
    }

    pub(super) fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        self.0.click(point).map(Into::into)
    }

    pub(super) fn set_viewport_width(&mut self, width: f32) {
        self.0.set_viewport_width(width);
    }

    pub(super) fn show_ghost_monsters(&mut self, enabled: bool) {
        self.0.show_ghost_monsters(enabled);
    }

    pub(super) fn show_always_run(&mut self, enabled: bool) {
        self.0.show_always_run(enabled);
    }

    pub(super) fn show_compatibility(
        &mut self,
        flags: redlink_definitions::CompatibilityFlags,
    ) {
        self.0.show_whole_line_slides(flags.slide_traces_whole_lines);
        self.0.show_corpse_slides(flags.corpses_slide_off_steps);
        self.0.show_plane_passing(flags.shots_pass_through_planes);
    }

    pub(super) fn show_screen_melt(&mut self, enabled: bool) {
        self.0.show_screen_melt(enabled);
    }

    pub(super) fn show_field_of_view(&mut self, degrees: f32) {
        self.0.show_field_of_view(degrees);
    }

    pub(super) fn show_hud_size(&mut self, blocks: u8) {
        self.0.show_hud_size(blocks);
    }

    pub(super) fn append_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        self.0.append_sprites(output);
    }
}

impl From<redlink_ui::DebugMenuAction> for MenuAction {
    fn from(action: redlink_ui::DebugMenuAction) -> Self {
        match action {
            redlink_ui::DebugMenuAction::Resume => Self::Resume,
            redlink_ui::DebugMenuAction::ToggleNoclip => Self::ToggleNoclip,
            redlink_ui::DebugMenuAction::ToggleFps => {
                Self::ToggleText(TextOption::Fps)
            }
            redlink_ui::DebugMenuAction::ToggleGhostMonsters => {
                Self::ToggleGhostMonsters
            }
            redlink_ui::DebugMenuAction::ToggleAlwaysRun => {
                Self::ToggleAlwaysRun
            }
            redlink_ui::DebugMenuAction::ToggleFieldOfView => {
                Self::ToggleFieldOfView
            }
            redlink_ui::DebugMenuAction::ChangeHudSize => Self::ChangeHudSize,
            redlink_ui::DebugMenuAction::ToggleScreenMelt => {
                Self::ToggleScreenMelt
            }
            redlink_ui::DebugMenuAction::ToggleWholeLineSlides => {
                Self::ToggleCompatibility(
                    CompatibilityOption::SlideAgainstExtendedLines,
                )
            }
            redlink_ui::DebugMenuAction::ToggleCorpseSlides => {
                Self::ToggleCompatibility(
                    CompatibilityOption::CorpsesSlideOffSteps,
                )
            }
            redlink_ui::DebugMenuAction::TogglePlanePassing => {
                Self::ToggleCompatibility(
                    CompatibilityOption::ShotsThroughPlanes,
                )
            }
            redlink_ui::DebugMenuAction::Quit => Self::Quit,
        }
    }
}
