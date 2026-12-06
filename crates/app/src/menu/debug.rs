use redlink_render::ScreenSprite;
use winit::keyboard::KeyCode;

use crate::screen::ScreenFont;
use crate::ui::{ScreenUi, ScreenUiId};

use super::{ITEM_STEP, MenuAction};

pub(super) struct DebugMenu {
    labels: ScreenUi,
    title_id: ScreenUiId,
    label_ids: [ScreenUiId; 4],
    cursor_id: ScreenUiId,
    selected: usize,
}

const DEBUG_ITEMS: [&str; 4] =
    ["RESUME GAME", "TOGGLE NOCLIP", "TOGGLE FPS", "QUIT GAME"];

impl DebugMenu {
    pub(super) fn new(font: ScreenFont) -> Self {
        let mut labels = ScreenUi::new(font.clone());
        let title = "REDLINK DEBUG";
        let title_x = (320.0 - font.measure_width(title)) * 0.5;
        let title_id = labels.add(title, [title_x, 64.0]);
        let label_ids =
            DEBUG_ITEMS.map(|label| labels.add(label, [74.0, 88.0]));
        for (index, id) in label_ids.iter().copied().enumerate() {
            let _ = labels.set_position(id, [74.0, debug_item_y(index)]);
        }
        let cursor_id = labels.add(">", [58.0, debug_item_y(0)]);
        Self { labels, title_id, label_ids, cursor_id, selected: 0 }
    }

    pub(super) fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match key {
            KeyCode::ArrowUp => self.select(self.selected.wrapping_add(3)),
            KeyCode::ArrowDown => self.select(self.selected + 1),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                return debug_action(self.selected);
            }
            _ => {}
        }
        None
    }

    pub(super) fn cursor_moved(&mut self, point: [f32; 2]) {
        if let Some(index) = debug_hit_item(point) {
            self.select(index);
        }
    }

    pub(super) fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        let index = debug_hit_item(point)?;
        self.select(index);
        debug_action(index)
    }

    pub(super) fn append_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        let _ = self.labels.set_visible(self.title_id, true);
        for id in self.label_ids {
            let _ = self.labels.set_visible(id, true);
        }
        let _ = self.labels.set_visible(self.cursor_id, true);
        let _ = self
            .labels
            .set_position(self.cursor_id, [58.0, debug_item_y(self.selected)]);
        self.labels.append_sprites(output);
    }

    fn select(&mut self, index: usize) {
        self.selected = index % DEBUG_ITEMS.len();
    }
}

fn debug_item_y(index: usize) -> f32 {
    88.0 + index as f32 * ITEM_STEP
}

fn debug_hit_item(point: [f32; 2]) -> Option<usize> {
    if point[0] < 58.0 || point[0] > 262.0 {
        return None;
    }
    DEBUG_ITEMS.iter().enumerate().find_map(|(index, _)| {
        let y = debug_item_y(index);
        (point[1] >= y - 3.0 && point[1] < y + ITEM_STEP - 3.0).then_some(index)
    })
}

fn debug_action(index: usize) -> Option<MenuAction> {
    match index {
        0 => Some(MenuAction::Resume),
        1 => Some(MenuAction::ToggleNoclip),
        2 => Some(MenuAction::ToggleFps),
        3 => Some(MenuAction::Quit),
        _ => None,
    }
}
