use redlink_render::ScreenSprite;

use redlink_resources::LumpName;

use crate::{
    ScreenFont, ScreenPicture, ScreenPictures, ScreenUi, ScreenUiBuilder,
    ScreenUiId,
};

const ITEM_STEP: f32 = 14.0;
const FIRST_ITEM_Y: f32 = 88.0;
const TITLE_Y: f32 = 64.0;
const TEXT_INSET: f32 = 12.0;
const STRIPE_TOP_OFFSET: f32 = 3.0;
const TEXT_DROP: f32 = 1.0;
const CURSOR_GAP: f32 = 10.0;
const STRIPE_TILE_WIDTH: f32 = 8.0;
const SCREEN_WIDTH: f32 = 320.0;
const DEBUG_ITEMS: [&str; 5] = [
    "RESUME GAME",
    "TOGGLE NOCLIP",
    "TOGGLE FPS",
    "GHOST MONSTERS: ON",
    "QUIT GAME",
];
const GHOST_MONSTERS_ITEM: usize = 3;
const GHOST_MONSTERS_OFF: &str = "GHOST MONSTERS: OFF";
const TITLE: &str = concat!("REDLINK V", env!("CARGO_PKG_VERSION"));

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
    bar_left: f32,
    bar_width: f32,
}

impl DebugMenu {
    #[must_use]
    pub fn new(font: ScreenFont, pictures: &ScreenPictures) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let stripe =
            [picture("M_LSLEFT"), picture("M_LSCNTR"), picture("M_LSRGHT")];
        let widest = DEBUG_ITEMS
            .iter()
            .copied()
            .chain([GHOST_MONSTERS_OFF])
            .map(|label| font.measure_width(label))
            .fold(0.0_f32, f32::max);
        let tiles =
            ((widest + TEXT_INSET * 2.0) / STRIPE_TILE_WIDTH).ceil() as usize;
        let bar_width = (tiles + 2) as f32 * STRIPE_TILE_WIDTH;
        let bar_left = ((SCREEN_WIDTH - bar_width) * 0.5).floor();
        let mut builder = ScreenUiBuilder::new(font.clone());
        add_stripes(&mut builder, stripe, tiles, bar_left);
        let title_x = (SCREEN_WIDTH - font.measure_width(TITLE)) * 0.5;
        let title_id = builder.text(TITLE, [title_x, TITLE_Y]);
        let label_x = bar_left + TEXT_INSET;
        let mut index = 0;
        let label_ids = DEBUG_ITEMS.map(|label| {
            let id = builder.text(label, [label_x, item_y(index) + TEXT_DROP]);
            index += 1;
            id
        });
        let cursor_id =
            builder.text(">", [bar_left - CURSOR_GAP, item_y(0) + TEXT_DROP]);
        Self {
            labels: builder.build(),
            title_id,
            label_ids,
            cursor_id,
            selected: 0,
            bar_left,
            bar_width,
        }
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
        if let Some(index) = self.hit_item(point) {
            self.select(index);
        }
    }

    pub fn click(&mut self, point: [f32; 2]) -> Option<DebugMenuAction> {
        let index = self.hit_item(point)?;
        self.select(index);
        action(index)
    }

    pub fn append_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        let _ = self.labels.set_visible(self.title_id, true);
        for id in self.label_ids {
            let _ = self.labels.set_visible(id, true);
        }
        let _ = self.labels.set_position(
            self.cursor_id,
            [self.bar_left - CURSOR_GAP, item_y(self.selected) + TEXT_DROP],
        );
        self.labels.append_sprites(output);
    }

    /// Shows whether arch-viles raise crushed corpses as ghost monsters.
    pub fn show_ghost_monsters(&mut self, enabled: bool) {
        let label =
            if enabled { "GHOST MONSTERS: ON" } else { GHOST_MONSTERS_OFF };
        if let Some(&id) = self.label_ids.get(GHOST_MONSTERS_ITEM) {
            let _ = self.labels.set_text(id, label);
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index % DEBUG_ITEMS.len();
    }

    fn hit_item(&self, point: [f32; 2]) -> Option<usize> {
        if point[0] < self.bar_left || point[0] > self.bar_left + self.bar_width
        {
            return None;
        }
        (0..DEBUG_ITEMS.len()).find(|&index| {
            let top = item_y(index) - STRIPE_TOP_OFFSET;
            point[1] >= top && point[1] < top + ITEM_STEP
        })
    }
}

fn add_stripes(
    builder: &mut ScreenUiBuilder,
    [left, center, right]: [Option<ScreenPicture>; 3],
    tiles: usize,
    bar_left: f32,
) {
    for index in 0..DEBUG_ITEMS.len() {
        let top = item_y(index) - STRIPE_TOP_OFFSET;
        if let Some(picture) = left {
            builder.picture(picture, [bar_left, top]);
        }
        if let Some(picture) = center {
            for tile in 0..tiles {
                let x = bar_left + (tile + 1) as f32 * STRIPE_TILE_WIDTH;
                builder.picture(picture, [x, top]);
            }
        }
        if let Some(picture) = right {
            let x = bar_left + (tiles + 1) as f32 * STRIPE_TILE_WIDTH;
            builder.picture(picture, [x, top]);
        }
    }
}

fn item_y(index: usize) -> f32 {
    FIRST_ITEM_Y + index as f32 * ITEM_STEP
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
