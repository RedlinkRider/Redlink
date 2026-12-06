//! Doom's WAD-art main menu and Redlink's F3 developer menu.

use redlink_definitions::IwadProfile;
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
const ITEM_STEP: f32 = 16.0;
const MAIN_ITEM_X: f32 = 97.0;
const SKULL_X: f32 = 65.0;
const SKULL_Y_OFFSET: f32 = -5.0;
const SKULL_FRAME_SECONDS: f32 = 8.0 / 35.0;
const SKILL_LABELS: [&str; 5] = [
    "I'M TOO YOUNG TO DIE",
    "HEY, NOT TOO ROUGH",
    "HURT ME PLENTY",
    "ULTRA-VIOLENCE",
    "NIGHTMARE!",
];
const EPISODE_LABELS: [&str; 4] = [
    "KNEE-DEEP IN THE DEAD",
    "THE SHORES OF HELL",
    "INFERNO",
    "THY FLESH CONSUMED",
];
const NIGHTMARE_MESSAGE: &str = "ARE YOU SURE? THIS SKILL LEVEL\nISN'T EVEN REMOTELY FAIR.\n\nPRESS Y OR N.";
const SHAREWARE_EPISODE_MESSAGE: &str = "THIS IS THE SHAREWARE VERSION OF DOOM.\n\nYOU NEED TO ORDER THE ENTIRE TRILOGY.\n\nPRESS A KEY.";
const SKILL_PICTURES: [&str; 5] =
    ["M_JKILL", "M_ROUGH", "M_HURT", "M_ULTRA", "M_NMARE"];

/// All optional WAD pictures used by the Doom menu and its cursor.
pub(super) fn picture_names(profile: IwadProfile) -> Vec<LumpName> {
    let names = [
        "M_DOOM", "M_NGAME", "M_OPTION", "M_LOADG", "M_SAVEG", "M_RDTHIS",
        "M_QUITG", "M_SKULL1", "M_SKULL2", "M_NEWG", "M_SKILL", "M_EPISOD",
        "M_JKILL", "M_ROUGH", "M_HURT", "M_ULTRA", "M_NMARE",
    ]
    .into_iter()
    .chain(profile.episode_title_pictures.iter().copied());
    names.filter_map(|name| LumpName::parse(name).ok()).collect()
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
    horizontal_offset: f32,
}

impl MenuController {
    pub(super) fn new(pictures: &ScreenPictures, episodes: Vec<u8>) -> Self {
        let font = pictures.font();
        Self {
            active: None,
            doom: DoomMenu::new(pictures, font.clone(), episodes),
            debug: DebugMenu::new(font),
            horizontal_offset: 0.0,
        }
    }

    pub(super) fn set_viewport_width(&mut self, width: f32) {
        self.horizontal_offset = (width - 320.0) * 0.5;
    }

    pub(super) fn active(&self) -> Option<MenuKind> {
        self.active
    }

    pub(super) fn open(&mut self, kind: MenuKind) {
        if kind == MenuKind::Doom {
            self.doom.reset_page();
        }
        self.active = Some(kind);
    }

    pub(super) fn close(&mut self) {
        self.doom.reset_page();
        self.active = None;
    }

    pub(super) fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match self.active? {
            MenuKind::Doom => self.doom.key(key),
            MenuKind::Debug => self.debug.key(key),
        }
    }

    pub(super) fn cursor_moved(&mut self, point: [f32; 2]) {
        let point = [point[0] - self.horizontal_offset, point[1]];
        match self.active {
            Some(MenuKind::Doom) => self.doom.cursor_moved(point),
            Some(MenuKind::Debug) => self.debug.cursor_moved(point),
            None => {}
        }
    }

    pub(super) fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        let point = [point[0] - self.horizontal_offset, point[1]];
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
        let first_sprite = output.len();
        match self.active {
            Some(MenuKind::Doom) => self.doom.append_sprites(elapsed, output),
            Some(MenuKind::Debug) => self.debug.append_sprites(output),
            None => {}
        }
        for sprite in output.get_mut(first_sprite..).into_iter().flatten() {
            sprite.position[0] += self.horizontal_offset;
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
    label_widths: [f32; MAIN_ITEM_LABELS.len()],
    cursor_id: ScreenUiId,
    new_game_title_id: ScreenUiId,
    skill_title_id: ScreenUiId,
    skill_label_ids: [ScreenUiId; SKILL_LABELS.len()],
    skill_label_widths: [f32; SKILL_LABELS.len()],
    skill_cursor_id: ScreenUiId,
    episode_title_id: ScreenUiId,
    episode_label_ids: [ScreenUiId; 4],
    episode_cursor_id: ScreenUiId,
    confirm_label_ids: Vec<ScreenUiId>,
    shareware_label_ids: Vec<ScreenUiId>,
    skill_pictures: [Option<ScreenPicture>; SKILL_PICTURES.len()],
    episode_pictures: [Option<ScreenPicture>; 4],
    episode_label_widths: [f32; 4],
    new_game_picture: Option<ScreenPicture>,
    skill_picture: Option<ScreenPicture>,
    episode_picture: Option<ScreenPicture>,
    episodes: Vec<u8>,
    available_episodes: Vec<u8>,
    chosen_episode: Option<u8>,
    episode_selected: usize,
    selected: usize,
    skill_selected: usize,
    page: DoomMenuPage,
    skull_frame: usize,
    skull_elapsed: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DoomMenuPage {
    Main,
    Episode,
    Skill,
    NightmareConfirm,
    EpisodeUnavailable,
}

impl DoomMenu {
    fn new(
        pictures: &ScreenPictures,
        font: ScreenFont,
        episodes: Vec<u8>,
    ) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let logo = picture("M_DOOM");
        let labels = MAIN_ITEM_NAMES.map(picture);
        let skulls = [picture("M_SKULL1"), picture("M_SKULL2")];
        let new_game_picture = picture("M_NEWG");
        let skill_picture = picture("M_SKILL");
        let episode_picture = picture("M_EPISOD");
        let skill_pictures = SKILL_PICTURES.map(picture);
        let episode_pictures =
            ["M_EPI1", "M_EPI2", "M_EPI3", "M_EPI4"].map(picture);
        let mut fallback = ScreenUi::new(font.clone());
        let title_id = fallback.add("DOOM", [94.0, 2.0]);
        let label_ids = MAIN_ITEM_LABELS
            .map(|label| fallback.add(label, [MAIN_ITEM_X, MAIN_ITEM_Y]));
        let label_widths =
            MAIN_ITEM_LABELS.map(|label| font.measure_width(label));
        let cursor_id = fallback.add(">", [SKULL_X, MAIN_ITEM_Y]);
        let new_game_title_id = fallback.add("NEW GAME", [96.0, 14.0]);
        let skill_title = "CHOOSE SKILL LEVEL";
        let skill_title_id = fallback.add(
            skill_title,
            [(320.0 - font.measure_width(skill_title)) * 0.5, 38.0],
        );
        let skill_label_ids =
            SKILL_LABELS.map(|label| fallback.add(label, [48.0, 63.0]));
        let skill_label_widths =
            SKILL_LABELS.map(|label| font.measure_width(label));
        let skill_cursor_id = fallback.add(">", [SKULL_X, MAIN_ITEM_Y]);
        let episode_title = "CHOOSE EPISODE";
        let episode_title_id = fallback.add(
            episode_title,
            [(320.0 - font.measure_width(episode_title)) * 0.5, 38.0],
        );
        let episode_label_ids =
            EPISODE_LABELS.map(|label| fallback.add(label, [48.0, 63.0]));
        let episode_label_widths =
            EPISODE_LABELS.map(|label| font.measure_width(label));
        let episode_cursor_id = fallback.add(">", [SKULL_X, MAIN_ITEM_Y]);
        let confirm_label_ids =
            add_centered_message(&mut fallback, &font, NIGHTMARE_MESSAGE);
        let shareware_label_ids = add_centered_message(
            &mut fallback,
            &font,
            SHAREWARE_EPISODE_MESSAGE,
        );
        let _ = fallback.set_visible(title_id, false);
        for id in label_ids {
            let _ = fallback.set_visible(id, false);
        }
        let _ = fallback.set_visible(cursor_id, false);
        let _ = fallback.set_visible(new_game_title_id, false);
        let _ = fallback.set_visible(skill_title_id, false);
        for id in skill_label_ids {
            let _ = fallback.set_visible(id, false);
        }
        let _ = fallback.set_visible(skill_cursor_id, false);
        let _ = fallback.set_visible(episode_title_id, false);
        for id in episode_label_ids {
            let _ = fallback.set_visible(id, false);
        }
        let _ = fallback.set_visible(episode_cursor_id, false);
        for id in confirm_label_ids.iter().copied() {
            let _ = fallback.set_visible(id, false);
        }
        for id in shareware_label_ids.iter().copied() {
            let _ = fallback.set_visible(id, false);
        }
        let available_episodes = episodes;
        let episodes = if available_episodes.is_empty() {
            Vec::new()
        } else {
            vec![1, 2, 3, 4]
        };
        Self {
            logo,
            labels,
            skulls,
            fallback,
            title_id,
            label_ids,
            label_widths,
            cursor_id,
            new_game_title_id,
            skill_title_id,
            skill_label_ids,
            skill_label_widths,
            skill_cursor_id,
            episode_title_id,
            episode_label_ids,
            episode_cursor_id,
            confirm_label_ids,
            shareware_label_ids,
            skill_pictures,
            episode_pictures,
            episode_label_widths,
            new_game_picture,
            skill_picture,
            episode_picture,
            episodes,
            available_episodes,
            chosen_episode: None,
            episode_selected: 0,
            selected: 0,
            skill_selected: 2,
            page: DoomMenuPage::Main,
            skull_frame: 0,
            skull_elapsed: 0.0,
        }
    }

    fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match self.page {
            DoomMenuPage::Episode => return self.episode_key(key),
            DoomMenuPage::Skill => return self.skill_key(key),
            DoomMenuPage::NightmareConfirm => {
                return self.confirm_key(key);
            }
            DoomMenuPage::EpisodeUnavailable => {
                self.page = DoomMenuPage::Episode;
                return None;
            }
            DoomMenuPage::Main => {}
        }
        match key {
            KeyCode::Escape => Some(MenuAction::Resume),
            KeyCode::ArrowUp => {
                self.move_selection(false);
                None
            }
            KeyCode::ArrowDown => {
                self.move_selection(true);
                None
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.main_action()
            }
            KeyCode::KeyN => {
                self.select(0);
                self.main_action()
            }
            _ => None,
        }
    }

    fn cursor_moved(&mut self, point: [f32; 2]) {
        if let Some(index) = self.selection_at(point) {
            self.set_page_selection(index);
        }
    }

    fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        match self.page {
            DoomMenuPage::NightmareConfirm => {
                confirm_hit(point)?;
                self.page = DoomMenuPage::Skill;
                None
            }
            DoomMenuPage::EpisodeUnavailable => {
                self.page = DoomMenuPage::Episode;
                None
            }
            DoomMenuPage::Main
            | DoomMenuPage::Episode
            | DoomMenuPage::Skill => {
                let index = self.selection_at(point)?;
                self.set_page_selection(index);
                self.activate_selection()
            }
        }
    }

    fn selection_at(&self, point: [f32; 2]) -> Option<usize> {
        match self.page {
            DoomMenuPage::Main => self.hit_item(point),
            DoomMenuPage::Episode => self.hit_episode(point),
            DoomMenuPage::Skill => self.hit_skill(point),
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable => None,
        }
    }

    fn set_page_selection(&mut self, index: usize) {
        match self.page {
            DoomMenuPage::Main => self.select(index),
            DoomMenuPage::Episode => self.episode_selected = index,
            DoomMenuPage::Skill => self.skill_selected = index,
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable => {}
        }
    }

    fn move_selection(&mut self, forward: bool) {
        let current = match self.page {
            DoomMenuPage::Main => self.selected,
            DoomMenuPage::Episode => self.episode_selected,
            DoomMenuPage::Skill => self.skill_selected,
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable => return,
        };
        let count = match self.page {
            DoomMenuPage::Main => MAIN_ITEM_NAMES.len(),
            DoomMenuPage::Episode => self.episodes.len(),
            DoomMenuPage::Skill => SKILL_LABELS.len(),
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable => return,
        };
        if count == 0 {
            return;
        }
        let next = if forward {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        self.set_page_selection(next);
    }

    fn activate_selection(&mut self) -> Option<MenuAction> {
        match self.page {
            DoomMenuPage::Main => self.main_action(),
            DoomMenuPage::Episode => self.choose_episode(),
            DoomMenuPage::Skill => self.choose_skill(),
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable => None,
        }
    }

    fn append_sprites(&mut self, elapsed: f32, output: &mut Vec<ScreenSprite>) {
        self.advance_skull(elapsed);
        match self.page {
            DoomMenuPage::Episode => {
                self.append_episode_sprites(output);
                return;
            }
            DoomMenuPage::Skill => {
                self.append_skill_sprites(output);
                return;
            }
            DoomMenuPage::NightmareConfirm => {
                self.append_confirm_sprites(output);
                return;
            }
            DoomMenuPage::EpisodeUnavailable => {
                self.append_shareware_sprites(output);
                return;
            }
            DoomMenuPage::Main => {}
        }
        let logo_drawn = append_picture(self.logo, [94.0, 2.0], output);
        let _ = self.fallback.set_visible(self.title_id, !logo_drawn);
        self.append_item_pictures(output);
        self.append_selection_cursor(
            MAIN_ITEM_X,
            MAIN_ITEM_Y,
            self.selected,
            self.cursor_id,
            output,
        );
        self.fallback.append_sprites(output);
        let _ = self.fallback.set_visible(self.title_id, false);
        let _ = self.fallback.set_visible(self.cursor_id, false);
    }

    fn skill_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match key {
            KeyCode::Escape | KeyCode::Backspace => {
                self.page = if !self.episodes.is_empty() {
                    self.episode_selected = 0;
                    DoomMenuPage::Episode
                } else {
                    DoomMenuPage::Main
                };
                None
            }
            KeyCode::ArrowUp => {
                self.move_selection(false);
                None
            }
            KeyCode::ArrowDown => {
                self.move_selection(true);
                None
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.choose_skill()
            }
            KeyCode::KeyI => self.choose_skill_at(0),
            KeyCode::KeyH => self.choose_skill_at(1),
            KeyCode::KeyU => self.choose_skill_at(3),
            KeyCode::KeyN => self.choose_skill_at(4),
            _ => None,
        }
    }

    fn main_action(&mut self) -> Option<MenuAction> {
        if self.selected == 0 {
            if !self.episodes.is_empty() {
                self.episode_selected = 0;
                self.page = DoomMenuPage::Episode;
            } else {
                self.chosen_episode = self.episodes.first().copied();
                self.skill_selected = 2;
                self.page = DoomMenuPage::Skill;
            }
            None
        } else {
            main_action(self.selected)
        }
    }

    fn append_skill_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        let _ = self.fallback.set_visible(self.title_id, false);
        let _ = self.fallback.set_visible(self.cursor_id, false);
        for id in self.label_ids {
            let _ = self.fallback.set_visible(id, false);
        }
        let _ = self
            .fallback
            .set_visible(self.skill_title_id, self.skill_picture.is_none());
        let _ = self.fallback.set_visible(
            self.new_game_title_id,
            self.new_game_picture.is_none(),
        );
        for (index, id) in self.skill_label_ids.iter().copied().enumerate() {
            let _ = self
                .fallback
                .set_position(id, [48.0, 63.0 + index as f32 * ITEM_STEP]);
            let _ = self.fallback.set_visible(id, true);
        }
        append_picture(self.new_game_picture, [96.0, 14.0], output);
        append_picture(self.skill_picture, [54.0, 38.0], output);
        for (index, picture) in self.skill_pictures.iter().copied().enumerate()
        {
            if append_picture(
                picture,
                [48.0, 63.0 + index as f32 * ITEM_STEP],
                output,
            ) && let Some(id) = self.skill_label_ids.get(index).copied()
            {
                let _ = self.fallback.set_visible(id, false);
            }
        }
        self.append_selection_cursor(
            48.0,
            63.0,
            self.skill_selected,
            self.skill_cursor_id,
            output,
        );
        self.fallback.append_sprites(output);
        let _ = self.fallback.set_visible(self.new_game_title_id, false);
        let _ = self.fallback.set_visible(self.skill_title_id, false);
        for id in self.skill_label_ids {
            let _ = self.fallback.set_visible(id, false);
        }
        let _ = self.fallback.set_visible(self.skill_cursor_id, false);
    }

    fn episode_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match key {
            KeyCode::Escape | KeyCode::Backspace => {
                self.page = DoomMenuPage::Main;
                None
            }
            KeyCode::ArrowUp => {
                self.move_selection(false);
                None
            }
            KeyCode::ArrowDown => {
                self.move_selection(true);
                None
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.choose_episode()
            }
            KeyCode::KeyK => self.choose_episode_at(0),
            KeyCode::KeyT => self.choose_episode_at(1),
            KeyCode::KeyI => self.choose_episode_at(2),
            _ => None,
        }
    }

    fn choose_episode(&mut self) -> Option<MenuAction> {
        let episode = self.episodes.get(self.episode_selected).copied()?;
        if self.available_episodes.contains(&episode) {
            self.chosen_episode = Some(episode);
            self.skill_selected = 2;
            self.page = DoomMenuPage::Skill;
        } else if episode == 4
            && [1, 2, 3]
                .iter()
                .all(|episode| self.available_episodes.contains(episode))
        {
            // Doom 1.10's registered game accepts this choice but starts
            // episode one because Thy Flesh Consumed requires Ultimate Doom.
            self.chosen_episode = Some(1);
            self.skill_selected = 2;
            self.page = DoomMenuPage::Skill;
        } else {
            self.page = DoomMenuPage::EpisodeUnavailable;
        }
        None
    }

    fn choose_episode_at(&mut self, index: usize) -> Option<MenuAction> {
        if index >= self.episodes.len() {
            return None;
        }
        self.episode_selected = index;
        self.choose_episode()
    }

    fn choose_skill(&mut self) -> Option<MenuAction> {
        let skill = skill_at(self.skill_selected)?;
        if skill == SkillLevel::Nightmare {
            self.page = DoomMenuPage::NightmareConfirm;
            None
        } else {
            self.begin_new_game(skill)
        }
    }

    fn choose_skill_at(&mut self, index: usize) -> Option<MenuAction> {
        self.skill_selected = index;
        self.choose_skill()
    }

    fn confirm_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        if key == KeyCode::KeyY {
            self.begin_new_game(SkillLevel::Nightmare)
        } else {
            self.page = DoomMenuPage::Skill;
            None
        }
    }

    fn begin_new_game(&mut self, skill: SkillLevel) -> Option<MenuAction> {
        self.page = DoomMenuPage::Main;
        Some(MenuAction::NewGame { episode: self.chosen_episode, skill })
    }

    fn append_episode_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        self.hide_main_fallback();
        append_picture(self.episode_picture, [54.0, 38.0], output);
        for episode in self.episodes.iter().copied() {
            let picture = usize::from(episode)
                .checked_sub(1)
                .and_then(|index| self.episode_pictures.get(index).copied())
                .flatten();
            let origin =
                [48.0, 63.0 + f32::from(episode.saturating_sub(1)) * ITEM_STEP];
            if !append_picture(picture, origin, output)
                && let Some(id) =
                    usize::from(episode).checked_sub(1).and_then(|index| {
                        self.episode_label_ids.get(index).copied()
                    })
            {
                let _ = self.fallback.set_position(id, origin);
                let _ = self.fallback.set_visible(id, true);
            }
        }
        if !self.episodes.is_empty() {
            let _ = self.fallback.set_visible(
                self.episode_title_id,
                self.episode_picture.is_none(),
            );
            if let Some(selected_episode) =
                self.episodes.get(self.episode_selected).copied()
            {
                self.append_selection_cursor(
                    48.0,
                    63.0,
                    usize::from(selected_episode.saturating_sub(1)),
                    self.episode_cursor_id,
                    output,
                );
            }
            self.fallback.append_sprites(output);
        }
        self.hide_episode_fallback();
    }

    fn append_confirm_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        self.append_message(false, output);
    }

    fn append_shareware_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        self.append_message(true, output);
    }

    fn append_message(
        &mut self,
        shareware: bool,
        output: &mut Vec<ScreenSprite>,
    ) {
        self.hide_main_fallback();
        if shareware {
            append_visible_text(
                &mut self.fallback,
                &self.shareware_label_ids,
                output,
            );
        } else {
            append_visible_text(
                &mut self.fallback,
                &self.confirm_label_ids,
                output,
            );
        }
    }

    fn hide_main_fallback(&mut self) {
        let _ = self.fallback.set_visible(self.title_id, false);
        let _ = self.fallback.set_visible(self.new_game_title_id, false);
        let _ = self.fallback.set_visible(self.cursor_id, false);
        for id in self.label_ids {
            let _ = self.fallback.set_visible(id, false);
        }
    }

    fn hide_episode_fallback(&mut self) {
        let _ = self.fallback.set_visible(self.episode_title_id, false);
        let _ = self.fallback.set_visible(self.episode_cursor_id, false);
        for id in self.episode_label_ids {
            let _ = self.fallback.set_visible(id, false);
        }
    }

    fn reset_page(&mut self) {
        self.page = DoomMenuPage::Main;
        self.selected = 0;
        self.episode_selected = 0;
        self.skill_selected = 2;
        self.chosen_episode = None;
    }

    fn hit_skill(&self, point: [f32; 2]) -> Option<usize> {
        self.skill_label_widths.iter().enumerate().find_map(|(index, width)| {
            let picture = self.skill_pictures.get(index).copied().flatten();
            let width =
                picture.map_or(*width, |picture| f32::from(picture.width));
            let height =
                picture.map_or(8.0, |picture| f32::from(picture.height));
            let y = 63.0 + index as f32 * ITEM_STEP;
            (point[0] >= 48.0
                && point[0] < 48.0 + width
                && point[1] >= y
                && point[1] < y + height)
                .then_some(index)
        })
    }

    fn hit_episode(&self, point: [f32; 2]) -> Option<usize> {
        self.episodes.iter().enumerate().find_map(|(index, episode)| {
            let label_index = usize::from(*episode).checked_sub(1)?;
            let y = 63.0 + label_index as f32 * ITEM_STEP;
            let picture =
                self.episode_pictures.get(label_index).copied().flatten();
            let width = picture.map_or(
                self.episode_label_widths
                    .get(label_index)
                    .copied()
                    .unwrap_or(72.0),
                |picture| f32::from(picture.width),
            );
            let height =
                picture.map_or(8.0, |picture| f32::from(picture.height));
            (point[0] >= 48.0
                && point[0] < 48.0 + width
                && point[1] >= y
                && point[1] < y + height)
                .then_some(index)
        })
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

    fn advance_skull(&mut self, elapsed: f32) {
        self.skull_elapsed += elapsed.max(0.0);
        while self.skull_elapsed >= SKULL_FRAME_SECONDS {
            self.skull_elapsed -= SKULL_FRAME_SECONDS;
            self.skull_frame = (self.skull_frame + 1) % self.skulls.len();
        }
    }

    fn append_selection_cursor(
        &mut self,
        menu_x: f32,
        menu_y: f32,
        selected: usize,
        fallback_id: ScreenUiId,
        output: &mut Vec<ScreenSprite>,
    ) {
        let cursor_y = menu_y + SKULL_Y_OFFSET + selected as f32 * ITEM_STEP;
        if let Some(picture) =
            self.skulls.get(self.skull_frame).copied().flatten()
        {
            append_picture(Some(picture), [menu_x - 32.0, cursor_y], output);
            let _ = self.fallback.set_visible(fallback_id, false);
        } else {
            let _ = self
                .fallback
                .set_position(fallback_id, [menu_x - 32.0, cursor_y]);
            let _ = self.fallback.set_visible(fallback_id, true);
        }
    }

    fn hit_item(&self, point: [f32; 2]) -> Option<usize> {
        self.labels.iter().enumerate().find_map(|(index, picture)| {
            let y = item_y(index);
            let (width, height, offset) = picture.map_or_else(
                || {
                    (
                        self.label_widths.get(index).copied().unwrap_or(72.0),
                        8.0,
                        [0, 0],
                    )
                },
                |picture| {
                    (
                        f32::from(picture.width),
                        f32::from(picture.height),
                        picture.offset,
                    )
                },
            );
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
        scale: [1.0, 1.0],
    });
    true
}

fn add_centered_message(
    layer: &mut ScreenUi,
    font: &ScreenFont,
    message: &str,
) -> Vec<ScreenUiId> {
    let lines = wrap_message(message, font, 272.0);
    let line_height = f32::from(font.line_height());
    let top = 100.0 - lines.len() as f32 * line_height * 0.5;
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            if line.is_empty() {
                return None;
            }
            let x = (320.0 - font.measure_width(line)) * 0.5;
            let id = layer.add(line, [x, top + index as f32 * line_height]);
            let _ = layer.set_visible(id, false);
            Some(id)
        })
        .collect()
}

fn append_visible_text(
    layer: &mut ScreenUi,
    ids: &[ScreenUiId],
    output: &mut Vec<ScreenSprite>,
) {
    for &id in ids {
        let _ = layer.set_visible(id, true);
    }
    layer.append_sprites(output);
    for &id in ids {
        let _ = layer.set_visible(id, false);
    }
}

fn wrap_message(
    message: &str,
    font: &ScreenFont,
    max_width: f32,
) -> Vec<String> {
    let mut wrapped = Vec::new();
    for paragraph in message.split('\n') {
        if paragraph.is_empty() {
            wrapped.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && font.measure_width(&candidate) > max_width {
                wrapped.push(std::mem::take(&mut line));
            }
            if line.is_empty() {
                line.push_str(word);
            } else {
                line.push(' ');
                line.push_str(word);
            }
        }
        if !line.is_empty() {
            wrapped.push(line);
        }
    }
    wrapped
}

fn item_y(index: usize) -> f32 {
    MAIN_ITEM_Y + index as f32 * ITEM_STEP
}

fn main_action(index: usize) -> Option<MenuAction> {
    (index == MAIN_ITEM_NAMES.len() - 1).then_some(MenuAction::Quit)
}

fn skill_at(index: usize) -> Option<SkillLevel> {
    Some(match index {
        0 => SkillLevel::Baby,
        1 => SkillLevel::Easy,
        2 => SkillLevel::Medium,
        3 => SkillLevel::Hard,
        4 => SkillLevel::Nightmare,
        _ => return None,
    })
}

fn confirm_hit(point: [f32; 2]) -> Option<bool> {
    (point[0] >= 96.0
        && point[0] < 224.0
        && point[1] >= 108.0
        && point[1] < 126.0)
        .then_some(point[0] >= 160.0)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_menu_hover_selects_the_item_under_the_pointer() {
        let pictures = ScreenPictures::default();
        let mut menu = DoomMenu::new(&pictures, pictures.font(), Vec::new());
        menu.cursor_moved([MAIN_ITEM_X + 1.0, item_y(4) + 1.0]);
        assert_eq!(menu.selected, 4);
    }

    #[test]
    fn main_menu_click_uses_the_same_hit_test_as_hover() {
        let pictures = ScreenPictures::default();
        let mut menu = DoomMenu::new(&pictures, pictures.font(), vec![1]);
        let action = menu.click([MAIN_ITEM_X + 1.0, item_y(0) + 1.0]);
        assert_eq!(action, None);
        assert_eq!(menu.page, DoomMenuPage::Episode);
    }

    #[test]
    fn centered_message_wrapping_keeps_lines_inside_the_reference_layout() {
        let font = ScreenPictures::default().font();
        let lines =
            wrap_message("A LONG WARNING\n\nPRESS Y OR N.", &font, 32.0);
        assert_eq!(lines.iter().filter(|line| line.is_empty()).count(), 1);
        assert!(lines.iter().all(|line| font.measure_width(line) <= 32.0));
    }
}
