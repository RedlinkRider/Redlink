use redlink_render::ScreenSprite;

use crate::{ScreenFont, ScreenUi, ScreenUiId};

const ITEM_STEP: f32 = 16.0;
const DEBUG_ITEMS: [&str; 5] = [
    "RESUME GAME",
    "TOGGLE NOCLIP",
    "TOGGLE FPS",
    "GHOST MONSTERS: ON",
    "QUIT GAME",
];
const GHOST_MONSTERS_ITEM: usize = 3;

/// Input that moves or activates a debug-menu selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DebugMenuInput {
    Previous,
    Next,
    Activate,
}

/// Session-level action selected from the debug menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DebugMenuAction {
    Resume,
    ToggleNoclip,
    ToggleFps,
    ToggleGhostMonsters,
    Quit,
}

/// Clickable developer menu presentation using the mounted bitmap font.
pub struct DebugMenu {
    labels: ScreenUi,
    title_id: ScreenUiId,
    label_ids: [ScreenUiId; DEBUG_ITEMS.len()],
    cursor_id: ScreenUiId,
    selected: usize,
}

impl DebugMenu {
    #[must_use]
    pub fn new(font: ScreenFont) -> Self {
        let mut labels = ScreenUi::new(font.clone());
        let title = "REDLINK DEBUG";
        let title_x = (320.0 - font.measure_width(title)) * 0.5;
        let title_id = labels.add(title, [title_x, 64.0]);
        let label_ids =
            DEBUG_ITEMS.map(|label| labels.add(label, [74.0, 88.0]));
        for (index, id) in label_ids.iter().copied().enumerate() {
            let _ = labels.set_position(id, [74.0, item_y(index)]);
        }
        let cursor_id = labels.add(">", [58.0, item_y(0)]);
        Self { labels, title_id, label_ids, cursor_id, selected: 0 }
    }

    pub fn input(&mut self, input: DebugMenuInput) -> Option<DebugMenuAction> {
        match input {
            DebugMenuInput::Previous => {
                self.select(self.selected.wrapping_add(DEBUG_ITEMS.len() - 1));
                None
            }
            DebugMenuInput::Next => {
                self.select(self.selected + 1);
                None
            }
            DebugMenuInput::Activate => action(self.selected),
        }
    }

    pub fn cursor_moved(&mut self, point: [f32; 2]) {
        if let Some(index) = hit_item(point) {
            self.select(index);
        }
    }

    pub fn click(&mut self, point: [f32; 2]) -> Option<DebugMenuAction> {
        let index = hit_item(point)?;
        self.select(index);
        action(index)
    }

    pub fn append_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        let _ = self.labels.set_visible(self.title_id, true);
        for id in self.label_ids {
            let _ = self.labels.set_visible(id, true);
        }
        let _ = self
            .labels
            .set_position(self.cursor_id, [58.0, item_y(self.selected)]);
        self.labels.append_sprites(output);
    }

    /// Shows whether arch-viles raise crushed corpses as ghost monsters.
    pub fn show_ghost_monsters(&mut self, enabled: bool) {
        let label =
            if enabled { "GHOST MONSTERS: ON" } else { "GHOST MONSTERS: OFF" };
        if let Some(&id) = self.label_ids.get(GHOST_MONSTERS_ITEM) {
            let _ = self.labels.set_text(id, label);
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index % DEBUG_ITEMS.len();
    }
}

fn item_y(index: usize) -> f32 {
    88.0 + index as f32 * ITEM_STEP
}

fn hit_item(point: [f32; 2]) -> Option<usize> {
    if point[0] < 58.0 || point[0] > 262.0 {
        return None;
    }
    DEBUG_ITEMS.iter().enumerate().find_map(|(index, _)| {
        let y = item_y(index);
        (point[1] >= y - 3.0 && point[1] < y + ITEM_STEP - 3.0).then_some(index)
    })
}

fn action(index: usize) -> Option<DebugMenuAction> {
    match index {
        0 => Some(DebugMenuAction::Resume),
        1 => Some(DebugMenuAction::ToggleNoclip),
        2 => Some(DebugMenuAction::ToggleFps),
        GHOST_MONSTERS_ITEM => Some(DebugMenuAction::ToggleGhostMonsters),
        4 => Some(DebugMenuAction::Quit),
        _ => None,
    }
}
