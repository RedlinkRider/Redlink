//! Doom's WAD-art main menu and Redlink's F12 developer menu.

mod debug;
mod options;

pub(super) use options::{next_gamma, next_screen_blocks};

use debug::DebugMenu;
pub(super) use options::CompatibilityOption;
use options::OptionsMenu;
#[cfg(test)]
pub(super) use options::listed_keys;
use redlink_definitions::menu_text::{
    MAIN_ITEM_LABELS, end_game_message, nightmare_message, quit_messages,
    quit_sounds, unavailable_episode_message,
};
use redlink_definitions::{
    GameDefinitions, GameMission, IwadProfile, MapNamingScheme, SoundEffect,
};
use redlink_engine::SkillLevel;
use redlink_input::Action;
use redlink_render::ScreenSprite;
use redlink_resources::LumpName;
use redlink_ui::{
    MainMenu, MainMenuContents, MainMenuItem, MenuMessage, MenuPage,
    MessageText, SkullCursor, message_hit,
};
use winit::keyboard::KeyCode;

use crate::accessibility::AccessibilityOption;
use crate::presentation_sounds::PresentationSounds;
use crate::screen::{ScreenFont, ScreenPictures};
#[cfg(feature = "devtools")]
use crate::settings::DevOption;
use crate::settings::{RedlinkSettings, TextOption};

const MAIN_ITEM_NAMES: [&str; 6] =
    ["M_NGAME", "M_OPTION", "M_LOADG", "M_SAVEG", "M_RDTHIS", "M_QUITG"];
const MAIN_ITEM_Y: f32 = 64.0;
const OPTIONS_ITEM: usize = 1;
const READ_THIS_ITEM: usize = 4;
const QUIT_ITEM: usize = 5;
/// Doom II drops Read This and lowers the rest by half an item. Source:
/// `M_Init`.
const MAIN_ITEM_Y_WITHOUT_READ_THIS: f32 = MAIN_ITEM_Y + 8.0;
/// Each help page and the origin its menu gives the skull cursor, as the 1.9
/// executables draw them. Source: `M_DrawReadThis1`, `M_DrawReadThis2`.
const DOOM_HELP_PAGES: [(&str, [f32; 2]); 2] =
    [("HELP2", [280.0, 185.0]), ("HELP1", [330.0, 175.0])];
const DOOM_II_HELP_PAGES: [(&str, [f32; 2]); 1] = [("HELP", [330.0, 165.0])];
/// One turn through the eight quit messages, one per tic.
const QUIT_CYCLE: f32 = 8.0 / 35.0;
/// All optional WAD pictures used by the Doom menu and its cursor.
pub(super) fn picture_names(profile: IwadProfile) -> Vec<LumpName> {
    let names = redlink_ui::main_menu_picture_names()
        .chain(MAIN_ITEM_NAMES)
        .chain(["M_LSLEFT", "M_LSCNTR", "M_LSRGHT"])
        .chain(["HELP", "HELP1", "HELP2"])
        .chain(options::PICTURE_NAMES)
        .chain(profile.episode_title_pictures.iter().copied());
    names.filter_map(|name| LumpName::parse(name).ok()).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuKind {
    Doom,
    Debug,
}

/// A function key that opens a classic menu page from the game. Source:
/// `M_Responder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuShortcut {
    SoundVolume,
    /// F1 shows the help screens.
    Help,
    /// F10 asks to quit; answering no returns to the game.
    Quit,
    /// F7 asks to end the game; answering no returns to it.
    EndGame,
}

/// What a message about saved games waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    target_arch = "wasm32",
    expect(dead_code, reason = "browser builds have no saved games")
)]
pub(super) enum SaveMessage {
    /// Any key. Source: `M_StartMessage` without input.
    Notice,
    /// Y to save. Source: `M_QuickSaveResponse`.
    Quicksave,
    /// Y to load. Source: `M_QuickLoadResponse`.
    Quickload,
}

impl SaveMessage {
    /// Does what `answer` asks for, and returns to the game.
    const fn answered(self, answer: bool) -> MenuAction {
        match self {
            Self::Quicksave if answer => MenuAction::Quicksave,
            Self::Quickload if answer => MenuAction::Quickload,
            _ => MenuAction::Resume,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuAction {
    Resume,
    NewGame {
        /// The map it starts on.
        map: LumpName,
        skill: SkillLevel,
    },
    ToggleNoclip,
    ToggleText(TextOption),
    SetPlayerName(String),
    ToggleGhostMonsters,
    ToggleCompatibility(CompatibilityOption),
    ToggleAlwaysRun,
    ToggleAlwaysAllowFists,
    ToggleMouselook,
    ToggleLookstrafe,
    ToggleDoubleClickUse,
    ToggleConfirmQuicksave,
    ToggleInvertMouse,
    ToggleScreenMelt,
    ToggleVsync,
    ToggleStretchSky,
    ToggleDynamicSky,
    #[cfg(feature = "devtools")]
    ToggleDev(DevOption),
    ChangeAccessibility {
        option: AccessibilityOption,
        increase: bool,
    },
    ChangeGamma {
        brighter: bool,
    },
    ToggleFieldOfView,
    ChangeFieldOfView {
        wider: bool,
    },
    BeginRebind(Action),
    #[cfg(not(target_arch = "wasm32"))]
    ChangeWindowSize {
        larger: bool,
    },
    ChangeHudSize,
    ToggleMessages,
    ChangeScreenSize {
        larger: bool,
    },
    ChangeVolume {
        volume: crate::settings::Volume,
        increase: bool,
    },
    ChangeMouseSensitivity {
        faster: bool,
    },
    /// Leaves the game for the title screen.
    EndGame,
    Quicksave,
    Quickload,
    Quit,
}

/// What the classic menu needs to know about the game.
pub(super) struct MenuGame {
    pub(super) definitions: &'static GameDefinitions,
    pub(super) episodes: Vec<u8>,
    pub(super) scheme: MapNamingScheme,
}

/// Owns the classic menu and the separately keyed developer menu.
pub(super) struct MenuController {
    active: Option<MenuKind>,
    /// Sounds from the last keys and clicks, drained each frame.
    sounds: PresentationSounds,
    doom: DoomMenu,
    debug: DebugMenu,
    horizontal_offset: f32,
}

impl MenuController {
    pub(super) fn new(
        game: &GameDefinitions,
        pictures: &ScreenPictures,
        episodes: Vec<u8>,
        scheme: MapNamingScheme,
        screen_width: f32,
    ) -> Self {
        let font = pictures.font();
        Self {
            active: None,
            sounds: PresentationSounds::default(),
            doom: DoomMenu::new(game, pictures, font.clone(), episodes, scheme),
            debug: DebugMenu::new(font, pictures, screen_width),
            horizontal_offset: 0.0,
        }
    }

    pub(super) fn set_viewport_width(&mut self, width: f32) {
        self.horizontal_offset = (width - 320.0) * 0.5;
        self.doom.viewport_width = width;
        self.debug.set_viewport_width(width);
    }

    /// The classic menu is laid out in 320 wide units and centred; the
    /// developer menu already spans the viewport.
    fn offset(&self) -> f32 {
        match self.active {
            Some(MenuKind::Doom) => self.horizontal_offset,
            _ => 0.0,
        }
    }

    pub(super) fn show_ghost_monsters(&mut self, enabled: bool) {
        self.debug.show_ghost_monsters(enabled);
        self.doom.options.ghost_monsters = enabled;
    }

    pub(super) fn show_compatibility(
        &mut self,
        flags: redlink_definitions::CompatibilityFlags,
    ) {
        self.debug.show_compatibility(flags);
        self.doom.options.compatibility = flags;
    }

    pub(super) fn show_screen_melt(&mut self, enabled: bool) {
        self.debug.show_screen_melt(enabled);
        self.doom.options.screen_melt = enabled;
    }

    pub(super) fn show_always_allow_fists(&mut self, enabled: bool) {
        self.doom.options.always_allow_fists = enabled;
    }

    pub(super) fn show_always_run(&mut self, enabled: bool) {
        self.debug.show_always_run(enabled);
        self.doom.options.always_run = enabled;
    }

    pub(super) fn show_field_of_view(&mut self, degrees: f32) {
        self.debug.show_field_of_view(degrees);
    }

    pub(super) fn show_messages(&mut self, shown: bool) {
        self.doom.options.messages_on = shown;
    }

    pub(super) fn show_mouse_sensitivity(&mut self, sensitivity: u8) {
        self.doom.options.mouse_sensitivity = sensitivity;
    }

    pub(super) fn show_double_click_use(&mut self, enabled: bool) {
        self.doom.options.double_click_use = enabled;
    }

    pub(super) fn show_lookstrafe(&mut self, enabled: bool) {
        self.doom.options.lookstrafe = enabled;
    }

    pub(super) fn show_mouselook(&mut self, enabled: bool) {
        self.doom.options.mouselook = enabled;
    }

    pub(super) fn show_invert_mouse(&mut self, enabled: bool) {
        self.doom.options.invert_mouse = enabled;
    }

    pub(super) fn show_vsync(&mut self, enabled: bool) {
        self.doom.options.vsync = enabled;
    }

    pub(super) fn show_gamma(&mut self, level: u8) {
        self.doom.options.gamma = level;
    }

    /// Shows the settings only the Options menu has.
    pub(super) fn show_redlink_settings(&mut self, settings: &RedlinkSettings) {
        self.doom.options.volumes = [
            settings.master_volume,
            settings.music_volume,
            settings.effects_volume,
        ];
        let options = &mut self.doom.options;
        options.shown_text = settings.shown_text;
        options.stretch_sky = settings.stretch_sky;
        options.dynamic_sky = settings.dynamic_sky;
        options.confirm_quicksave = settings.confirm_quicksave;
        options.accessibility = settings.accessibility;
        options.dev = settings.dev;
        options.player_name.clone_from(&settings.player_name);
        options.bindings = settings.bindings.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            options.window_size = settings.window_size;
        }
    }

    pub(super) fn show_binding_capture(&mut self, action: Option<Action>) {
        self.doom.options.binding_capture = action;
    }

    /// Shows the developer switches that last one level.
    pub(super) const fn show_level_switches(
        &mut self,
        free_flight: bool,
        freeze: bool,
    ) {
        self.doom.options.free_flight = free_flight;
        self.doom.options.freeze = freeze;
    }

    pub(super) fn show_options_field_of_view(&mut self, degrees: f32) {
        self.doom.options.field_of_view_degrees = degrees;
    }

    pub(super) fn show_hud_size(&mut self, blocks: u8) {
        self.doom.options.screen_blocks = blocks;
        self.debug.show_hud_size(blocks);
    }

    /// Whether the menu shows a full-screen page, which hides everything
    /// behind it.
    pub(super) fn covers_screen(&self) -> bool {
        self.active == Some(MenuKind::Doom)
            && self.doom.page == DoomMenuPage::ReadThis
    }

    pub(super) fn active(&self) -> Option<MenuKind> {
        self.active
    }

    pub(super) fn open(&mut self, kind: MenuKind) {
        if kind == MenuKind::Doom {
            self.doom.reset_page();
            self.sounds.push(SoundEffect::Switch);
        }
        self.active = Some(kind);
    }

    pub(super) fn close(&mut self) {
        self.doom.reset_page();
        self.active = None;
    }

    /// Opens the classic menu at the page a function key shows.
    pub(super) fn open_shortcut(&mut self, shortcut: MenuShortcut) {
        self.open(MenuKind::Doom);
        match shortcut {
            MenuShortcut::SoundVolume => self.doom.open_sound_volume(),
            MenuShortcut::Help => self.doom.open_help(),
            MenuShortcut::Quit => {
                self.doom.open_quit_confirm();
                self.doom.from_game = true;
            }
            MenuShortcut::EndGame => {
                if self.doom.open_end_game() {
                    self.doom.from_game = true;
                } else {
                    self.close();
                }
            }
        }
    }

    /// Shows `text` on the open classic menu, over any page.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn show_save_message(&mut self, page: SaveMessage, text: &str) {
        self.doom.message = self.doom.main_menu.message_text(text);
        self.doom.page = DoomMenuPage::Save(page);
    }

    /// Tells the menu whether a game is being played.
    pub(super) fn set_in_game(&mut self, in_game: bool) {
        self.doom.in_game = in_game;
    }

    /// Toggles the detail level as F5 does and returns whether it is now
    /// high.
    pub(super) fn toggle_detail(&mut self) -> bool {
        self.doom.options.toggle_detail()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn take_sounds(&mut self) -> Vec<SoundEffect> {
        self.sounds.take()
    }

    pub(super) fn key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match self.active? {
            MenuKind::Doom => {
                let page = self.doom.page;
                let slider = self.doom.selected_slider();
                let before = self.doom.sound_selection();
                let action = self.doom.key(key);
                let moved = before != self.doom.sound_selection();
                let outcome =
                    Outcome { page, slider, acted: action.is_some(), moved };
                if let Some(sound) = key_sound(key, outcome) {
                    self.sounds.push(sound);
                }
                if action == Some(MenuAction::Quit) {
                    self.sounds.push(self.doom.quit_sound());
                }
                action
            }
            MenuKind::Debug => self.debug.key(key),
        }
    }

    /// Whether a name is being typed, which takes every key.
    pub(super) fn editing_name(&self) -> bool {
        self.active == Some(MenuKind::Doom)
            && self.doom.options.name_edit.is_some()
    }

    pub(super) fn name_key(
        &mut self,
        key: Option<KeyCode>,
        text: Option<&str>,
    ) -> Option<MenuAction> {
        self.doom.options.name_key(key, text)
    }

    pub(super) fn cursor_moved(&mut self, point: [f32; 2]) {
        let point = [point[0] - self.offset(), point[1]];
        match self.active {
            Some(MenuKind::Doom) => self.doom.cursor_moved(point),
            Some(MenuKind::Debug) => self.debug.cursor_moved(point),
            None => {}
        }
    }

    pub(super) fn scroll(&mut self, forward: bool) {
        if self.active == Some(MenuKind::Doom)
            && self.doom.page == DoomMenuPage::Options
        {
            self.doom.scroll_options(forward);
        }
    }

    pub(super) fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        let point = [point[0] - self.offset(), point[1]];
        match self.active? {
            MenuKind::Doom => {
                let page = self.doom.page;
                let slider = self.doom.selected_slider();
                let before = self.doom.sound_selection();
                let action = self.doom.click(point);
                let moved = before != self.doom.sound_selection();
                let outcome =
                    Outcome { page, slider, acted: action.is_some(), moved };
                if let Some(sound) = click_sound(outcome) {
                    self.sounds.push(sound);
                }
                action
            }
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
        let offset = self.offset();
        for sprite in output.get_mut(first_sprite..).into_iter().flatten() {
            sprite.position[0] += offset;
        }
    }
}

struct DoomMenu {
    main_menu: MainMenu,
    skull: SkullCursor,
    /// The sounds a quit picks from, by the menu's tic count.
    quit_sounds: [&'static str; 8],
    quit_message_count: usize,
    quit_message: usize,
    quit_clock: f32,
    main_items: Vec<usize>,
    help_page: usize,
    viewport_width: f32,
    options: OptionsMenu,
    episodes: Vec<u8>,
    available_episodes: Vec<u8>,
    chosen_episode: Option<u8>,
    episode_selected: usize,
    selected: usize,
    skill_selected: usize,
    page: DoomMenuPage,
    /// The text of a [`DoomMenuPage::Save`] page.
    message: MessageText,
    /// Whether a function key opened the quit message from the game, so
    /// answering no returns there.
    from_game: bool,
    /// Whether a game is being played, which End Game needs. Source:
    /// `usergame`.
    in_game: bool,
}

impl DoomMenuPage {
    /// Pages that show a message the player answers or dismisses.
    const fn is_message(self) -> bool {
        matches!(
            self,
            Self::NightmareConfirm
                | Self::EpisodeUnavailable
                | Self::QuitConfirm
                | Self::EndGameConfirm
                | Self::Save(_)
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DoomMenuPage {
    Main,
    Episode,
    Skill,
    NightmareConfirm,
    EpisodeUnavailable,
    QuitConfirm,
    EndGameConfirm,
    Save(SaveMessage),
    ReadThis,
    Options,
}

/// The episodes the menu lists: the first three even when they are missing,
/// since the shareware refuses them with a message, and the fourth only when
/// it is there. Source: `M_Init`.
fn listed_episodes(available: &[u8]) -> Vec<u8> {
    match available.last() {
        None => Vec::new(),
        Some(&last) => (1..=last.max(3)).collect(),
    }
}

/// The map a new game starts on, in `episode` if the game has episodes.
fn first_map(episode: Option<u8>) -> Option<LumpName> {
    let name = episode
        .map_or_else(|| "MAP01".to_owned(), |number| format!("E{number}M1"));
    LumpName::parse(&name).ok()
}

/// The main menu's items; only Doom has Read This.
fn main_items(scheme: MapNamingScheme) -> Vec<usize> {
    (0..MAIN_ITEM_NAMES.len())
        .filter(|&item| {
            item != READ_THIS_ITEM || scheme == MapNamingScheme::Episodes
        })
        .collect()
}

fn main_menu(
    game: &GameDefinitions,
    pictures: &ScreenPictures,
    font: ScreenFont,
    scheme: MapNamingScheme,
    items: &[usize],
) -> MainMenu {
    let items = MAIN_ITEM_NAMES
        .into_iter()
        .zip(MAIN_ITEM_LABELS)
        .enumerate()
        .filter(|(item, _)| items.contains(item))
        .map(|(_, (picture, label))| MainMenuItem { picture, label })
        .collect();
    let (top, help_pages): (_, &[_]) = match scheme {
        MapNamingScheme::Episodes => (MAIN_ITEM_Y, &DOOM_HELP_PAGES),
        MapNamingScheme::Numbered => {
            (MAIN_ITEM_Y_WITHOUT_READ_THIS, &DOOM_II_HELP_PAGES)
        }
    };
    let contents = MainMenuContents {
        items,
        top,
        help_pages,
        nightmare_message: nightmare_message(game),
        end_game_message: end_game_message(game),
        unavailable_message: unavailable_episode_message(game),
        quit_messages: &quit_messages(game, GameMission::for_scheme(scheme)),
    };
    MainMenu::new(pictures, font, &contents)
}

impl DoomMenu {
    fn new(
        game: &GameDefinitions,
        pictures: &ScreenPictures,
        font: ScreenFont,
        episodes: Vec<u8>,
        scheme: MapNamingScheme,
    ) -> Self {
        let main_items = main_items(scheme);
        let mission = GameMission::for_scheme(scheme);
        Self {
            main_menu: main_menu(
                game,
                pictures,
                font.clone(),
                scheme,
                &main_items,
            ),
            skull: SkullCursor::new(pictures),
            options: OptionsMenu::new(pictures, font),
            quit_sounds: quit_sounds(mission),
            quit_message_count: quit_messages(game, mission).len(),
            quit_message: 0,
            quit_clock: 0.0,
            main_items,
            help_page: 0,
            viewport_width: 320.0,
            episodes: listed_episodes(&episodes),
            available_episodes: episodes,
            chosen_episode: None,
            episode_selected: 0,
            selected: 0,
            skill_selected: 2,
            page: DoomMenuPage::Main,
            message: MessageText::default(),
            from_game: false,
            in_game: false,
        }
    }

    /// The page as [`MainMenu`] draws it; none for Options.
    fn shown_page(&self) -> Option<MenuPage<'_>> {
        Some(match self.page {
            DoomMenuPage::Main => MenuPage::Main { selected: self.selected },
            DoomMenuPage::Episode => MenuPage::Episode {
                episodes: &self.episodes,
                selected: self.episode_selected,
            },
            DoomMenuPage::Skill => {
                MenuPage::Skill { selected: self.skill_selected }
            }
            DoomMenuPage::NightmareConfirm => {
                MenuPage::Message(MenuMessage::Nightmare)
            }
            DoomMenuPage::EpisodeUnavailable => {
                MenuPage::Message(MenuMessage::EpisodeUnavailable)
            }
            DoomMenuPage::QuitConfirm => {
                MenuPage::Message(MenuMessage::Quit(self.quit_message))
            }
            DoomMenuPage::EndGameConfirm => {
                MenuPage::Message(MenuMessage::EndGame)
            }
            DoomMenuPage::Save(_) => MenuPage::Text(&self.message),
            DoomMenuPage::ReadThis => MenuPage::Help(self.help_page),
            DoomMenuPage::Options => return None,
        })
    }

    fn append_sprites(&mut self, elapsed: f32, output: &mut Vec<ScreenSprite>) {
        self.skull.advance(elapsed);
        self.quit_clock = (self.quit_clock + elapsed.max(0.0)) % QUIT_CYCLE;
        let Some(page) = self.shown_page() else {
            self.append_options_sprites(output);
            return;
        };
        self.main_menu.append_sprites(
            page,
            &self.skull,
            self.viewport_width,
            output,
        );
    }

    fn sound_selection(&self) -> (DoomMenuPage, [usize; 5], &'static str) {
        let (category, option) = self.options.sound_selection();
        (
            self.page,
            [
                self.selected,
                self.episode_selected,
                self.skill_selected,
                self.help_page,
                option,
            ],
            category,
        )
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
            DoomMenuPage::QuitConfirm => return self.quit_key(key),
            DoomMenuPage::EndGameConfirm => return self.end_game_key(key),
            DoomMenuPage::Save(SaveMessage::Notice) => {
                return Some(MenuAction::Resume);
            }
            DoomMenuPage::Save(page) => {
                return Some(page.answered(message_answer(key)?));
            }
            DoomMenuPage::ReadThis => return self.read_this_key(key),
            DoomMenuPage::Options => return self.options_key(key),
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
            KeyCode::KeyN => self.choose_item(0),
            KeyCode::KeyO => self.choose_item(OPTIONS_ITEM),
            KeyCode::KeyR => self.choose_item(READ_THIS_ITEM),
            KeyCode::KeyQ => self.choose_item(QUIT_ITEM),
            _ => None,
        }
    }

    fn cursor_moved(&mut self, point: [f32; 2]) {
        if self.options.name_edit.is_some() {
            return;
        }
        if let Some(index) = self.selection_at(point) {
            self.set_page_selection(index);
        }
    }

    fn click(&mut self, point: [f32; 2]) -> Option<MenuAction> {
        if self.options.name_edit.is_some() {
            return self.options.finish_name();
        }
        if self.page == DoomMenuPage::Options && self.click_scrollbar(point) {
            return None;
        }
        match self.page {
            DoomMenuPage::NightmareConfirm => {
                if !message_hit(point) {
                    return None;
                }
                self.page = DoomMenuPage::Skill;
                None
            }
            DoomMenuPage::QuitConfirm => {
                if !message_hit(point) {
                    return None;
                }
                self.leave_quit_confirm()
            }
            DoomMenuPage::EndGameConfirm => {
                if !message_hit(point) {
                    return None;
                }
                self.leave_end_game_confirm()
            }
            DoomMenuPage::Save(page) => {
                let hit = page == SaveMessage::Notice || message_hit(point);
                hit.then(|| page.answered(false))
            }
            DoomMenuPage::ReadThis => {
                self.turn_help_page();
                None
            }
            DoomMenuPage::EpisodeUnavailable => {
                self.page = DoomMenuPage::Episode;
                None
            }
            DoomMenuPage::Main
            | DoomMenuPage::Episode
            | DoomMenuPage::Skill
            | DoomMenuPage::Options => {
                let index = self.selection_at(point)?;
                self.set_page_selection(index);
                self.activate_selection()
            }
        }
    }

    fn selection_at(&self, point: [f32; 2]) -> Option<usize> {
        match self.shown_page() {
            Some(page) => self.main_menu.row_at(page, point),
            None => self.option_at(point),
        }
    }

    fn set_page_selection(&mut self, index: usize) {
        match self.page {
            DoomMenuPage::Main => self.select(index),
            DoomMenuPage::Episode => self.episode_selected = index,
            DoomMenuPage::Skill => self.skill_selected = index,
            DoomMenuPage::Options => self.select_option(index),
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable
            | DoomMenuPage::QuitConfirm
            | DoomMenuPage::EndGameConfirm
            | DoomMenuPage::Save(_)
            | DoomMenuPage::ReadThis => {}
        }
    }

    fn move_selection(&mut self, forward: bool) {
        let current = match self.page {
            DoomMenuPage::Main => self.selected,
            DoomMenuPage::Episode => self.episode_selected,
            DoomMenuPage::Skill => self.skill_selected,
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable
            | DoomMenuPage::QuitConfirm
            | DoomMenuPage::EndGameConfirm
            | DoomMenuPage::Save(_)
            | DoomMenuPage::ReadThis
            | DoomMenuPage::Options => return,
        };
        let count = match self.page {
            DoomMenuPage::Main => self.main_items.len(),
            DoomMenuPage::Episode => self.episodes.len(),
            DoomMenuPage::Skill => 5,
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable
            | DoomMenuPage::QuitConfirm
            | DoomMenuPage::EndGameConfirm
            | DoomMenuPage::Save(_)
            | DoomMenuPage::ReadThis
            | DoomMenuPage::Options => return,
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
            DoomMenuPage::Options => self.choose_option(),
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable
            | DoomMenuPage::QuitConfirm
            | DoomMenuPage::EndGameConfirm
            | DoomMenuPage::Save(_)
            | DoomMenuPage::ReadThis => None,
        }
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

    fn choose_item(&mut self, item: usize) -> Option<MenuAction> {
        let row = self.main_items.iter().position(|&each| each == item)?;
        self.select(row);
        self.main_action()
    }

    fn main_action(&mut self) -> Option<MenuAction> {
        let item = self.main_items.get(self.selected).copied()?;
        if item == QUIT_ITEM {
            self.open_quit_confirm();
            return None;
        }
        if item == OPTIONS_ITEM {
            self.open_options();
            return None;
        }
        if item == READ_THIS_ITEM {
            self.open_help();
            return None;
        }
        if item == 0 {
            if !self.episodes.is_empty() {
                self.episode_selected = 0;
                self.page = DoomMenuPage::Episode;
            } else {
                self.chosen_episode = self.episodes.first().copied();
                self.skill_selected = 2;
                self.page = DoomMenuPage::Skill;
            }
        }
        None
    }

    /// Whether the selected Options row is a slider that Enter and the
    /// arrows step, rather than a toggle or an action.
    fn selected_slider(&self) -> bool {
        self.page == DoomMenuPage::Options && self.options.selected_is_slider()
    }

    /// Picks one of the quit sounds by the menu's tic count, which needs no
    /// gameplay random source. Source: `M_QuitResponse`, `gametic >> 2`.
    fn quit_sound(&self) -> SoundEffect {
        let tic = (self.quit_clock * 35.0) as usize;
        let lump =
            self.quit_sounds.get((tic / 4) % 8).copied().unwrap_or_default();
        SoundEffect::Monster(lump)
    }

    /// Picks the message by the clock, as the original does by game tic.
    /// Source: `M_QuitDOOM`.
    fn open_quit_confirm(&mut self) {
        let count = self.quit_message_count.max(1);
        self.quit_message = (self.quit_clock * 35.0) as usize % count;
        self.page = DoomMenuPage::QuitConfirm;
    }

    fn open_help(&mut self) {
        if self.main_menu.help_page_count() > 0 {
            self.help_page = 0;
            self.page = DoomMenuPage::ReadThis;
        }
    }

    /// Answering no returns to the game when a function key asked.
    fn leave_quit_confirm(&mut self) -> Option<MenuAction> {
        if self.from_game {
            return Some(MenuAction::Resume);
        }
        self.page = DoomMenuPage::Main;
        None
    }

    /// Enter or a click turns the page; the last page returns to the main
    /// menu. Source: `M_ReadThis2`, `M_FinishReadThis`.
    fn read_this_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.turn_help_page();
            }
            KeyCode::Escape | KeyCode::Backspace => {
                self.page = DoomMenuPage::Main;
            }
            _ => {}
        }
        None
    }

    fn turn_help_page(&mut self) {
        self.help_page += 1;
        if self.help_page >= self.main_menu.help_page_count() {
            self.page = DoomMenuPage::Main;
        }
    }

    /// Asks to end the game, and returns whether it asked: outside a game
    /// End Game does nothing. Source: `M_EndGame`.
    fn open_end_game(&mut self) -> bool {
        if self.in_game {
            self.page = DoomMenuPage::EndGameConfirm;
        }
        self.in_game
    }

    /// Answering no returns to the game when F7 asked, else to Options.
    fn leave_end_game_confirm(&mut self) -> Option<MenuAction> {
        if self.from_game {
            return Some(MenuAction::Resume);
        }
        self.page = DoomMenuPage::Options;
        None
    }

    fn end_game_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match message_answer(key)? {
            true => Some(MenuAction::EndGame),
            false => self.leave_end_game_confirm(),
        }
    }

    fn quit_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        match message_answer(key)? {
            true => Some(MenuAction::Quit),
            false => self.leave_quit_confirm(),
        }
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
        if message_answer(key)? {
            self.begin_new_game(SkillLevel::Nightmare)
        } else {
            self.page = DoomMenuPage::Skill;
            None
        }
    }

    fn begin_new_game(&mut self, skill: SkillLevel) -> Option<MenuAction> {
        self.page = DoomMenuPage::Main;
        let map = first_map(self.chosen_episode)?;
        Some(MenuAction::NewGame { map, skill })
    }

    fn reset_page(&mut self) {
        self.page = DoomMenuPage::Main;
        self.options.name_edit = None;
        self.from_game = false;
        self.selected = 0;
        self.episode_selected = 0;
        self.skill_selected = 2;
        self.chosen_episode = None;
    }

    fn select(&mut self, index: usize) {
        self.selected = index % self.main_items.len().max(1);
    }
}

/// What one menu key or click did, for choosing its sound.
#[derive(Clone, Copy)]
struct Outcome {
    /// The page before the key or click.
    page: DoomMenuPage,
    /// Whether the selected row is a slider.
    slider: bool,
    /// Whether it changed a setting or opened a page with an action.
    acted: bool,
    /// Whether the page or the selection changed.
    moved: bool,
}

/// The sound a menu key plays. Source: `M_Responder`.
fn key_sound(key: KeyCode, outcome: Outcome) -> Option<SoundEffect> {
    let Outcome { page, acted, moved, .. } = outcome;
    if page.is_message() {
        return (acted || moved).then_some(SoundEffect::ExitSwitch);
    }
    match key {
        KeyCode::Escape => Some(SoundEffect::ExitSwitch),
        KeyCode::Backspace => (acted || moved).then_some(SoundEffect::Switch),
        KeyCode::ArrowUp | KeyCode::ArrowDown => {
            moved.then_some(SoundEffect::PlatformStop)
        }
        KeyCode::ArrowLeft | KeyCode::ArrowRight => {
            // A slider steps; a toggle sounds like Enter does on it.
            if outcome.slider {
                acted.then_some(SoundEffect::StoneMove)
            } else {
                acted.then_some(SoundEffect::Pistol)
            }
        }
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
            activate_sound(outcome)
        }
        // Letter jumps play the cursor sound, as the original does.
        KeyCode::KeyN
        | KeyCode::KeyO
        | KeyCode::KeyR
        | KeyCode::KeyQ
        | KeyCode::KeyI
        | KeyCode::KeyH
        | KeyCode::KeyU
        | KeyCode::KeyK
        | KeyCode::KeyT => moved.then_some(SoundEffect::PlatformStop),
        _ => None,
    }
}

/// The sound a click plays, as Enter's does for the row it hits.
fn click_sound(outcome: Outcome) -> Option<SoundEffect> {
    if outcome.page.is_message() {
        (outcome.acted || outcome.moved).then_some(SoundEffect::ExitSwitch)
    } else {
        activate_sound(outcome)
    }
}

/// Enter on a slider steps it, as a switch; on any other row it plays the
/// pistol sound. Source: `M_Responder`, `KEY_ENTER`.
fn activate_sound(outcome: Outcome) -> Option<SoundEffect> {
    if outcome.slider {
        outcome.acted.then_some(SoundEffect::StoneMove)
    } else {
        (outcome.acted || outcome.moved).then_some(SoundEffect::Pistol)
    }
}

/// A menu message is answered by Y, or dismissed by N, Space or Escape; other
/// keys are ignored. Source: `M_Responder`.
fn message_answer(key: KeyCode) -> Option<bool> {
    match key {
        KeyCode::KeyY => Some(true),
        KeyCode::KeyN | KeyCode::Space | KeyCode::Escape => Some(false),
        _ => None,
    }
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

#[cfg(all(test, feature = "devtools"))]
mod recorded;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::ScreenPicture;

    #[test]
    fn main_menu_hover_selects_the_item_under_the_pointer() {
        let pictures = ScreenPictures::default();
        let mut menu = DoomMenu::new(
            GameDefinitions::builtin(),
            &pictures,
            pictures.font(),
            Vec::new(),
            MapNamingScheme::Episodes,
        );
        menu.cursor_moved([98.0, menu.main_menu.item_y(4) + 1.0]);
        assert_eq!(menu.selected, 4);
    }

    #[test]
    fn menu_rows_select_wherever_the_pointer_is_across_the_screen() {
        let pictures = ScreenPictures::default();
        let mut menu = DoomMenu::new(
            GameDefinitions::builtin(),
            &pictures,
            pictures.font(),
            vec![1],
            MapNamingScheme::Episodes,
        );
        for (x, row) in [(-60.0, 3), (380.0, 1), (0.0, 2)] {
            menu.cursor_moved([x, menu.main_menu.item_y(row) + 1.0]);
            assert_eq!(menu.selected, row, "{x}");
        }
        menu.click([300.0, menu.main_menu.item_y(0) + 1.0]);
        assert_eq!(menu.page, DoomMenuPage::Episode);
        menu.cursor_moved([-40.0, 63.0 + 1.0]);
        assert_eq!(menu.click([-40.0, 63.0 + 1.0]), None);
        assert_eq!(menu.page, DoomMenuPage::Skill);
        menu.cursor_moved([400.0, 63.0 + 4.0 * 16.0 + 1.0]);
        assert_eq!(menu.skill_selected, 4);
    }

    #[test]
    fn main_menu_click_uses_the_same_hit_test_as_hover() {
        let pictures = ScreenPictures::default();
        let mut menu = DoomMenu::new(
            GameDefinitions::builtin(),
            &pictures,
            pictures.font(),
            vec![1],
            MapNamingScheme::Episodes,
        );
        let action = menu.click([98.0, menu.main_menu.item_y(0) + 1.0]);
        assert_eq!(action, None);
        assert_eq!(menu.page, DoomMenuPage::Episode);
    }

    #[test]
    fn doom_ii_drops_read_this_and_lowers_the_main_menu() {
        let pictures = ScreenPictures::default();
        let mut menu = DoomMenu::new(
            GameDefinitions::builtin(),
            &pictures,
            pictures.font(),
            vec![1],
            MapNamingScheme::Numbered,
        );
        assert_eq!(menu.main_items, [0, 1, 2, 3, QUIT_ITEM]);
        assert_eq!(menu.main_menu.item_y(0), MAIN_ITEM_Y + 8.0);
        assert_eq!(menu.key(KeyCode::KeyR), None);
        assert_eq!(menu.page, DoomMenuPage::Main);
        menu.key(KeyCode::KeyQ);
        assert_eq!((menu.selected, menu.page), (4, DoomMenuPage::QuitConfirm));
    }

    #[test]
    fn read_this_turns_its_pages_then_returns_to_the_main_menu() {
        let picture =
            ScreenPicture { image: 0, width: 320, height: 200, offset: [0, 0] };
        let pictures = ScreenPictures::new(
            ["HELP1", "HELP2"]
                .map(|name| (LumpName::parse(name).unwrap(), picture))
                .into(),
            None,
        );
        let mut menu = DoomMenu::new(
            GameDefinitions::builtin(),
            &pictures,
            pictures.font(),
            vec![1],
            MapNamingScheme::Episodes,
        );
        menu.key(KeyCode::KeyR);
        assert_eq!((menu.page, menu.help_page), (DoomMenuPage::ReadThis, 0));
        menu.key(KeyCode::KeyA);
        menu.key(KeyCode::Enter);
        assert_eq!((menu.page, menu.help_page), (DoomMenuPage::ReadThis, 1));
        menu.click([10.0, 10.0]);
        assert_eq!(menu.page, DoomMenuPage::Main);
    }

    fn controller() -> MenuController {
        let pictures = ScreenPictures::default();
        MenuController::new(
            GameDefinitions::builtin(),
            &pictures,
            vec![1],
            MapNamingScheme::Episodes,
            320.0,
        )
    }

    #[test]
    fn answering_a_message_dismisses_it_with_the_exit_switch() {
        let mut menu = controller();
        menu.open(MenuKind::Doom);
        menu.take_sounds();
        menu.key(KeyCode::KeyQ);
        assert_eq!(menu.take_sounds(), [SoundEffect::PlatformStop]);
        menu.key(KeyCode::KeyX);
        assert!(menu.take_sounds().is_empty());
        menu.key(KeyCode::KeyN);
        assert_eq!(menu.take_sounds(), [SoundEffect::ExitSwitch]);
    }

    #[test]
    fn backspace_goes_to_the_previous_menu_with_the_switch_sound() {
        let mut menu = controller();
        menu.open(MenuKind::Doom);
        menu.key(KeyCode::KeyO);
        menu.take_sounds();
        menu.key(KeyCode::Backspace);
        assert_eq!(menu.take_sounds(), [SoundEffect::Switch]);
        menu.key(KeyCode::Backspace);
        assert!(menu.take_sounds().is_empty());
    }

    #[test]
    fn slider_steps_and_enter_on_a_slider_play_the_stone_move_sound() {
        let mut menu = controller();
        menu.open_shortcut(MenuShortcut::SoundVolume);
        menu.take_sounds();
        assert!(menu.key(KeyCode::ArrowRight).is_some());
        assert_eq!(menu.take_sounds(), [SoundEffect::StoneMove]);
        assert!(menu.key(KeyCode::Enter).is_some());
        assert_eq!(menu.take_sounds(), [SoundEffect::StoneMove]);
    }

    #[test]
    fn quit_confirmation_plays_the_exit_switch_then_a_mission_quit_sound() {
        let mut menu = controller();
        menu.open_shortcut(MenuShortcut::Quit);
        menu.take_sounds();
        assert_eq!(menu.key(KeyCode::KeyY), Some(MenuAction::Quit));
        assert_eq!(
            menu.take_sounds(),
            [
                SoundEffect::ExitSwitch,
                SoundEffect::Monster(quit_sounds(GameMission::Doom)[0]),
            ]
        );
    }

    #[test]
    fn the_quit_sound_follows_the_menu_tic_count() {
        let mut menu = controller();
        menu.doom.quit_clock = 4.0 / 35.0;
        assert_eq!(menu.doom.quit_sound(), SoundEffect::Monster("DSDMPAIN"));
        menu.doom.quit_clock = 1.0;
        assert_eq!(menu.doom.quit_sound(), SoundEffect::Monster("DSPLDETH"));
        menu.doom.quit_clock = 3.0;
        assert_eq!(menu.doom.quit_sound(), SoundEffect::Monster("DSPOPAIN"));
    }
}
