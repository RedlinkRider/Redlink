//! Doom's WAD-art main menu and Redlink's F3 developer menu.

use redlink_engine::SkillLevel;
use redlink_render::ScreenSprite;
use redlink_resources::LumpName;
use winit::keyboard::KeyCode;

use crate::screen::{ScreenFont, ScreenPicture, ScreenPictures};
use crate::ui::{ScreenUi, ScreenUiId};

const MAIN_ITEM_NAMES: [&str; 6] =
    ["M_NGAME", "M_OPTION", "M_LOADG", "M_SAVEG", "M_RDTHIS", "M_QUITG"];
const MAIN_ITEM_LABELS: [&str; 6] = [
    "NEW GAME",
    "OPTIONS",
    "LOAD GAME",
    "SAVE GAME",
    "READ THIS!",
    "QUIT GAME",
];
const MAIN_ITEM_Y: f32 = 64.0;
const MAIN_MENU_VERTICAL_OFFSET: f32 = 8.0;
const ITEM_STEP: f32 = 16.0;
const MAIN_ITEM_X: f32 = 97.0;
const SKULL_X: f32 = 65.0;
const SKULL_Y_OFFSET: f32 = -5.0;
const SKULL_FRAME_SECONDS: f32 = 8.0 / 35.0;

/// All optional WAD pictures used by the Doom menu and its cursor.
pub(super) fn picture_names() -> Vec<LumpName> {
    [
        "M_DOOM", "M_NGAME", "M_OPTION", "M_LOADG", "M_SAVEG", "M_RDTHIS",
        "M_QUITG", "M_SKULL1", "M_SKULL2",
    ]
    .into_iter()
    .filter_map(|name| LumpName::parse(name).ok())
    .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuKind {
    Doom,
    Debug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuAction {
    Resume,
    NewGame { episode: Option<u8>, skill: SkillLevel },
    ToggleNoclip,
    ToggleFps,
    Quit,
}

/// Owns the classic menu and the separately keyed developer menu.
pub(super) struct MenuController {
    active: Option<MenuKind>,
    doom: DoomMenu,
    debug: DebugMenu,
}

impl MenuController {
    pub(super) fn new(pictures: &ScreenPictures, _episodes: Vec<u8>) -> Self {
        let font = pictures.font();
        Self {
            active: None,
            doom: DoomMenu::new(pictures, font.clone()),
            debug: DebugMenu::new(font),
        }
    }

    pub(super) fn active(&self) -> Option<MenuKind> {
        self.active
    }

    pub(super) fn open(&mut self, kind: MenuKind) {
        self.active = Some(kind);
    }

    pub(super) fn close(&mut self) {
        self.active = None;
    }

    pub(super) fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match self.active? {
            MenuKind::Doom => self.doom.key(key),
            MenuKind::Debug => self.debug.key(key),
        }
    }

    pub(super) fn cursor_moved(&mut self, point: [f32; 2]) {
        match self.active {
            Some(MenuKind::Doom) => self.doom.cursor_moved(point),
            Some(MenuKind::Debug) => self.debug.cursor_moved(point),
            None => {}
        }
    }

    pub(super) fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        match self.active? {
            MenuKind::Doom => self.doom.click(point),
            MenuKind::Debug => self.debug.click(point),
        }
    }

    pub(super) fn advance(
        &mut self,
        elapsed: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        match self.active {
            Some(MenuKind::Doom) => self.doom.append_sprites(elapsed, output),
            Some(MenuKind::Debug) => self.debug.append_sprites(output),
            None => {}
        }
    }
}

struct DoomMenu {
    logo: Option<ScreenPicture>,
    labels: [Option<ScreenPicture>; MAIN_ITEM_NAMES.len()],
    skulls: [Option<ScreenPicture>; 2],
    fallback: ScreenUi,
    title_id: ScreenUiId,
    label_ids: [ScreenUiId; MAIN_ITEM_NAMES.len()],
    cursor_id: ScreenUiId,
    selected: usize,
    skull_frame: usize,
    skull_elapsed: f32,
}

impl DoomMenu {
    fn new(pictures: &ScreenPictures, font: ScreenFont) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let logo = picture("M_DOOM");
        let labels = MAIN_ITEM_NAMES.map(picture);
        let skulls = [picture("M_SKULL1"), picture("M_SKULL2")];
        let mut fallback = ScreenUi::new(font);
        let title_id =
            fallback.add("DOOM", [125.0, 10.0 + MAIN_MENU_VERTICAL_OFFSET]);
        let label_ids = MAIN_ITEM_LABELS
            .map(|label| fallback.add(label, [MAIN_ITEM_X, MAIN_ITEM_Y]));
        let cursor_id = fallback.add(">", [SKULL_X, MAIN_ITEM_Y]);
        let _ = fallback.set_visible(title_id, false);
        for id in label_ids {
            let _ = fallback.set_visible(id, false);
        }
        let _ = fallback.set_visible(cursor_id, false);
        Self {
            logo,
            labels,
            skulls,
            fallback,
            title_id,
            label_ids,
            cursor_id,
            selected: 0,
            skull_frame: 0,
            skull_elapsed: 0.0,
        }
    }

    fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match key {
            KeyCode::ArrowUp => {
                self.select(
                    self.selected.wrapping_add(MAIN_ITEM_NAMES.len() - 1),
                );
                None
            }
            KeyCode::ArrowDown => {
                self.select(self.selected + 1);
                None
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                main_action(self.selected)
            }
            _ => None,
        }
    }

    fn cursor_moved(&mut self, point: [f32; 2]) {
        if let Some(index) = self.hit_item(point) {
            self.select(index);
        }
    }

    fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        let index = self.hit_item(point)?;
        self.select(index);
        main_action(index)
    }

    fn append_sprites(&mut self, elapsed: f32, output: &mut Vec<ScreenSprite>) {
        self.skull_elapsed += elapsed.max(0.0);
        while self.skull_elapsed >= SKULL_FRAME_SECONDS {
            self.skull_elapsed -= SKULL_FRAME_SECONDS;
            self.skull_frame = (self.skull_frame + 1) % self.skulls.len();
        }
        let logo_drawn = append_picture(
            self.logo,
            [94.0, 2.0 + MAIN_MENU_VERTICAL_OFFSET],
            output,
        );
        let _ = self.fallback.set_visible(self.title_id, !logo_drawn);
        self.append_item_pictures(output);
        if self.append_skull(output) {
            let _ = self.fallback.set_visible(self.cursor_id, false);
        } else {
            let _ = self.fallback.set_position(
                self.cursor_id,
                [SKULL_X, item_y(self.selected) + SKULL_Y_OFFSET],
            );
            let _ = self.fallback.set_visible(self.cursor_id, true);
        }
        self.fallback.append_sprites(output);
        let _ = self.fallback.set_visible(self.title_id, false);
        let _ = self.fallback.set_visible(self.cursor_id, false);
    }

    fn append_item_pictures(&mut self, output: &mut Vec<ScreenSprite>) {
        for (index, picture) in self.labels.iter().copied().enumerate() {
            if !append_picture(picture, [MAIN_ITEM_X, item_y(index)], output) {
                if let Some(id) = self.label_ids.get(index).copied() {
                    let _ = self.fallback.set_visible(id, true);
                }
            } else if let Some(id) = self.label_ids.get(index).copied() {
                let _ = self.fallback.set_visible(id, false);
            }
        }
    }

    fn append_skull(&self, output: &mut Vec<ScreenSprite>) -> bool {
        let Some(picture) =
            self.skulls.get(self.skull_frame).copied().flatten()
        else {
            return false;
        };
        append_picture(
            Some(picture),
            [SKULL_X, item_y(self.selected) + SKULL_Y_OFFSET],
            output,
        )
    }

    fn hit_item(&self, point: [f32; 2]) -> Option<usize> {
        self.labels.iter().enumerate().find_map(|(index, picture)| {
            let y = item_y(index);
            let (width, height, offset) =
                picture.map_or((72.0, 8.0, [0, 0]), |picture| {
                    (
                        f32::from(picture.width),
                        f32::from(picture.height),
                        picture.offset,
                    )
                });
            let left = MAIN_ITEM_X - f32::from(offset[0]);
            let top = y - f32::from(offset[1]);
            (point[0] >= left
                && point[0] < left + width
                && point[1] >= top
                && point[1] < top + height)
                .then_some(index)
        })
    }

    fn select(&mut self, index: usize) {
        self.selected = index % MAIN_ITEM_NAMES.len();
    }
}

struct DebugMenu {
    labels: ScreenUi,
    title_id: ScreenUiId,
    label_ids: [ScreenUiId; 4],
    cursor_id: ScreenUiId,
    selected: usize,
}

const DEBUG_ITEMS: [&str; 4] =
    ["RESUME GAME", "TOGGLE NOCLIP", "TOGGLE FPS", "QUIT GAME"];

impl DebugMenu {
    fn new(font: ScreenFont) -> Self {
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

    fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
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

    fn cursor_moved(&mut self, point: [f32; 2]) {
        if let Some(index) = debug_hit_item(point) {
            self.select(index);
        }
    }

    fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        let index = debug_hit_item(point)?;
        self.select(index);
        debug_action(index)
    }

    fn append_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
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

fn append_picture(
    picture: Option<ScreenPicture>,
    origin: [f32; 2],
    output: &mut Vec<ScreenSprite>,
) -> bool {
    let Some(picture) = picture else {
        return false;
    };
    output.push(ScreenSprite {
        image: picture.image,
        position: [
            origin[0] - f32::from(picture.offset[0]),
            origin[1] - f32::from(picture.offset[1]),
        ],
    });
    true
}

fn item_y(index: usize) -> f32 {
    MAIN_ITEM_Y + MAIN_MENU_VERTICAL_OFFSET + index as f32 * ITEM_STEP
}

fn main_action(index: usize) -> Option<MenuAction> {
    (index == MAIN_ITEM_NAMES.len() - 1).then_some(MenuAction::Quit)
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
