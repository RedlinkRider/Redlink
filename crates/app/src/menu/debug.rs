use redlink_render::ScreenSprite;
use redlink_ui::{DebugMenu as Presentation, DebugMenuInput};
use winit::keyboard::KeyCode;

use crate::screen::{ScreenFont, ScreenPictures};

use super::MenuAction;

pub(super) struct DebugMenu(Presentation);

impl DebugMenu {
    pub(super) fn new(font: ScreenFont, pictures: &ScreenPictures) -> Self {
        Self(Presentation::new(font, pictures))
    }

    pub(super) fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        let input = match key {
            KeyCode::ArrowUp => DebugMenuInput::Previous,
            KeyCode::ArrowDown => DebugMenuInput::Next,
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

    pub(super) fn show_ghost_monsters(&mut self, enabled: bool) {
        self.0.show_ghost_monsters(enabled);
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
            redlink_ui::DebugMenuAction::ToggleFps => Self::ToggleFps,
            redlink_ui::DebugMenuAction::ToggleGhostMonsters => {
                Self::ToggleGhostMonsters
            }
            redlink_ui::DebugMenuAction::Quit => Self::Quit,
        }
    }
}
