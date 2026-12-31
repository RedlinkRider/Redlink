//! Redlink’s Options menu.

mod accessibility;
mod classic;
#[cfg(feature = "devtools")]
mod dev;
mod keybindings;

#[cfg(test)]
pub(crate) use keybindings::listed_keys;

use redlink_input::Action;
use redlink_render::{GAMMA_LEVELS, ScreenSprite};
use redlink_ui::{OptionsContents, OptionsLayout, OptionsPage, OptionsRow};
use winit::keyboard::KeyCode;

use classic::ClassicOptions;

use super::{DoomMenu, DoomMenuPage, MenuAction};
use crate::accessibility::{Accessibility, AccessibilityOption};
use crate::bindings::Bindings;
use crate::screen::{ScreenFont, ScreenPictures};
#[cfg(feature = "devtools")]
use crate::settings::DevOption;
#[cfg(not(target_arch = "wasm32"))]
use crate::settings::WindowSize;
use crate::settings::{
    DevSettings, PLAYER_NAME_LENGTH, RedlinkSettings, ShownText, TextOption,
    player_name,
};

const COMING_SOON: &str = "Coming Soon";

#[derive(Clone, Copy)]
enum Entry {
    Category(&'static str, &'static [Self]),
    Setting(&'static str, Setting),
    /// Names the rows under it; the selection skips it.
    Heading(&'static str),
    /// The keys bound to a gameplay action.
    Action(&'static str, Action),
    /// Keys handled outside the gameplay bindings.
    Keys(&'static str, &'static [KeyCode]),
    /// A use of the mouse.
    Mouse(&'static str, &'static str),
    /// Stands for the settings a category does not have yet.
    ComingSoon,
}

impl Entry {
    const fn label(self) -> &'static str {
        match self {
            Self::Category(label, _)
            | Self::Setting(label, _)
            | Self::Heading(label)
            | Self::Action(label, _)
            | Self::Keys(label, _)
            | Self::Mouse(label, _) => label,
            Self::ComingSoon => COMING_SOON,
        }
    }

    const fn selectable(self) -> bool {
        !matches!(self, Self::Heading(_))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Setting {
    Volume(crate::settings::Volume),
    FieldOfView,
    AlwaysRun,
    AlwaysAllowFists,
    Mouselook,
    Lookstrafe,
    DoubleClickUse,
    ConfirmQuicksave,
    InvertMouse,
    Messages,
    ScreenMelt,
    Vsync,
    StretchSky,
    DynamicSky,
    #[cfg(not(target_arch = "wasm32"))]
    WindowSize,
    Gamma,
    HudSize,
    ShowText(TextOption),
    PlayerName,
    MouseSensitivity,
    Compatibility(CompatibilityOption),
    Accessibility(AccessibilityOption),
    #[cfg(feature = "devtools")]
    Dev(DevOption),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CompatibilityOption {
    GhostMonsters,
    SlideAgainstExtendedLines,
    CorpsesSlideOffSteps,
    ShotsThroughPlanes,
    BlockmapHitscanMisses,
    BlocklinkMisses,
    InfinitelyTallThings,
    SkyDuringInvulnerability,
    HallOfMirrors,
    PositiveMovesSplitOnly,
    MonsterTelefragsMap30,
    LostSoulLimit,
    SoundsCutOnRemoval,
}

impl CompatibilityOption {
    /// The level's flag for this quirk; none for ghost monsters, which it
    /// keeps apart.
    pub(crate) fn flag_mut(
        self,
        flags: &mut redlink_definitions::CompatibilityFlags,
    ) -> Option<&mut bool> {
        use CompatibilityOption as Option;
        Some(match self {
            Option::SlideAgainstExtendedLines => {
                &mut flags.slide_traces_whole_lines
            }
            Option::CorpsesSlideOffSteps => &mut flags.corpses_slide_off_steps,
            Option::ShotsThroughPlanes => &mut flags.shots_pass_through_planes,
            Option::BlockmapHitscanMisses => &mut flags.blockmap_hitscan_miss,
            Option::BlocklinkMisses => &mut flags.blocklink_misses,
            Option::InfinitelyTallThings => &mut flags.infinitely_tall_things,
            Option::SkyDuringInvulnerability => {
                &mut flags.sky_unaffected_by_invulnerability
            }
            Option::HallOfMirrors => &mut flags.hall_of_mirrors,
            Option::PositiveMovesSplitOnly => {
                &mut flags.positive_moves_split_only
            }
            Option::MonsterTelefragsMap30 => {
                &mut flags.monsters_telefrag_on_map30
            }
            Option::LostSoulLimit => &mut flags.lost_soul_limit,
            Option::SoundsCutOnRemoval => &mut flags.sounds_cut_on_removal,
            Option::GhostMonsters => return None,
        })
    }
}

const COMPATIBILITY_LABEL: &str = "Compatibility";
const PLAYER_LABEL: &str = "Player Settings";

const COMPATIBILITY: &[Entry] = &[
    Entry::Setting(
        "Arch-vile Ghosts",
        Setting::Compatibility(CompatibilityOption::GhostMonsters),
    ),
    Entry::Setting(
        "Hitscan Blockmap Misses",
        Setting::Compatibility(CompatibilityOption::BlockmapHitscanMisses),
    ),
    Entry::Setting(
        "Blocklink Misses",
        Setting::Compatibility(CompatibilityOption::BlocklinkMisses),
    ),
    Entry::Setting(
        "Infinitely Tall Things",
        Setting::Compatibility(CompatibilityOption::InfinitelyTallThings),
    ),
    Entry::Setting(
        "Sky Under Invulnerability",
        Setting::Compatibility(CompatibilityOption::SkyDuringInvulnerability),
    ),
    Entry::Setting(
        "Hall of Mirrors",
        Setting::Compatibility(CompatibilityOption::HallOfMirrors),
    ),
    Entry::Setting(
        "Positive Movement Splitting",
        Setting::Compatibility(CompatibilityOption::PositiveMovesSplitOnly),
    ),
    Entry::Setting(
        "Monster Telefrags on MAP30",
        Setting::Compatibility(CompatibilityOption::MonsterTelefragsMap30),
    ),
    Entry::Setting(
        "Lost Soul Limit",
        Setting::Compatibility(CompatibilityOption::LostSoulLimit),
    ),
    Entry::Setting(
        "Sounds Cut on Removal",
        Setting::Compatibility(CompatibilityOption::SoundsCutOnRemoval),
    ),
];

const FIELD_OF_VIEW: Entry =
    Entry::Setting("Field of View", Setting::FieldOfView);
const ALWAYS_ALLOW_FISTS: Entry =
    Entry::Setting("Toggle Fists and Chainsaw", Setting::AlwaysAllowFists);
const ALWAYS_RUN: Entry = Entry::Setting("Always Run", Setting::AlwaysRun);
const SHOW_MESSAGES: Entry = Entry::Setting("Messages", Setting::Messages);
const SCREEN_MELT: Entry =
    Entry::Setting("Melt Transitions", Setting::ScreenMelt);
const VSYNC: Entry = Entry::Setting("Vertical Sync", Setting::Vsync);
const STRETCH_SKY: Entry = Entry::Setting("Stretch Sky", Setting::StretchSky);
const DYNAMIC_SKY: Entry = Entry::Setting("Dynamic Sky", Setting::DynamicSky);
#[cfg(not(target_arch = "wasm32"))]
const WINDOW_SIZE: Entry = Entry::Setting("Window Size", Setting::WindowSize);
const GAMMA: Entry = Entry::Setting("Gamma Correction", Setting::Gamma);
const HUD_SIZE: Entry = Entry::Setting("HUD Size", Setting::HudSize);
const MOUSE_SPEED: Entry =
    Entry::Setting("Mouse Sensitivity", Setting::MouseSensitivity);
const LOOKSTRAFE: Entry = Entry::Setting("Lookstrafe", Setting::Lookstrafe);
const DOUBLE_CLICK_USE: Entry =
    Entry::Setting("Double-Click to Use", Setting::DoubleClickUse);
const CONFIRM_QUICKSAVE: Entry =
    Entry::Setting("Confirm Quicksave", Setting::ConfirmQuicksave);
const MOUSELOOK: Entry = Entry::Setting("Mouselook", Setting::Mouselook);
const INVERT_MOUSE: Entry =
    Entry::Setting("Invert Vertical Look", Setting::InvertMouse);
const DISPLAY_OPTIONS: &[Entry] = &[
    Entry::Heading("Screen"),
    FIELD_OF_VIEW,
    #[cfg(not(target_arch = "wasm32"))]
    WINDOW_SIZE,
    GAMMA,
    VSYNC,
    Entry::Heading(""),
    Entry::Heading("Effects"),
    SCREEN_MELT,
    STRETCH_SKY,
    DYNAMIC_SKY,
];
const SHOW_FPS: Entry =
    Entry::Setting("Show FPS", Setting::ShowText(TextOption::Fps));
const SHOW_MAP_STATS: Entry =
    Entry::Setting("Show Map Stats", Setting::ShowText(TextOption::MapStats));
const SHOW_MAP_TITLE: Entry =
    Entry::Setting("Show Map Title", Setting::ShowText(TextOption::MapTitle));
const SHOW_SPEED: Entry =
    Entry::Setting("Show Speed", Setting::ShowText(TextOption::Speed));
const SHOW_LAST_COMMANDS: Entry = Entry::Setting(
    "Show Last Commands",
    Setting::ShowText(TextOption::LastCommands),
);
const PLAYER_NAME: Entry = Entry::Setting("Player Name", Setting::PlayerName);
const SOUND_VOLUME: Entry = Entry::Category(
    "Audio",
    &[
        Entry::Setting(
            "Master Volume",
            Setting::Volume(crate::settings::Volume::Master),
        ),
        Entry::Setting(
            "Music Volume",
            Setting::Volume(crate::settings::Volume::Music),
        ),
        Entry::Setting(
            "Sound Effects Volume",
            Setting::Volume(crate::settings::Volume::Effects),
        ),
    ],
);

const CATEGORIES: &[Entry] = &[
    Entry::Category("General Settings", &[SHOW_MESSAGES, CONFIRM_QUICKSAVE]),
    Entry::Category(keybindings::LABEL, keybindings::ROWS),
    Entry::Category(
        "Mouse Controls",
        &[MOUSE_SPEED, MOUSELOOK, LOOKSTRAFE, INVERT_MOUSE, DOUBLE_CLICK_USE],
    ),
    Entry::Category("Controller Setup", &[Entry::ComingSoon]),
    Entry::Category("Gameplay", &[ALWAYS_RUN, ALWAYS_ALLOW_FISTS]),
    Entry::Category(COMPATIBILITY_LABEL, COMPATIBILITY),
    Entry::Category("Display", DISPLAY_OPTIONS),
    SOUND_VOLUME,
    Entry::Category("Automap", &[SHOW_MAP_STATS, SHOW_MAP_TITLE]),
    Entry::Category(
        "HUD",
        &[HUD_SIZE, SHOW_MESSAGES, SHOW_FPS, SHOW_SPEED, SHOW_LAST_COMMANDS],
    ),
    Entry::Category(accessibility::LABEL, accessibility::ROWS),
    Entry::Category(PLAYER_LABEL, &[PLAYER_NAME]),
    #[cfg(feature = "devtools")]
    Entry::Category(dev::LABEL, dev::ROWS),
];
const OPTIONS: Entry = Entry::Category("Options", CATEGORIES);

/// The screen sizes the slider spans, as view blocks.
const SCREEN_BLOCKS: std::ops::RangeInclusive<u8> = 3..=11;
pub(super) const PICTURE_NAMES: [&str; 16] = [
    "M_OPTTTL", "M_ENDGAM", "M_MESSG", "M_DETAIL", "M_SCRNSZ", "M_MSENS",
    "M_SVOL", "M_MSGON", "M_MSGOFF", "M_GDHIGH", "M_GDLOW", "M_THERML",
    "M_THERMM", "M_THERMR", "M_THERMO", "DOORTRAK",
];

pub(super) struct OptionsMenu {
    classic: ClassicOptions,
    page: OptionsPage,
    pub(super) messages_on: bool,
    pub(super) screen_blocks: u8,
    pub(super) mouse_sensitivity: u8,
    pub(super) volumes: [u8; 3],
    pub(super) field_of_view_degrees: f32,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) window_size: WindowSize,
    pub(super) always_run: bool,
    pub(super) always_allow_fists: bool,
    pub(super) mouselook: bool,
    pub(super) lookstrafe: bool,
    pub(super) double_click_use: bool,
    pub(super) confirm_quicksave: bool,
    pub(super) invert_mouse: bool,
    pub(super) screen_melt: bool,
    pub(super) vsync: bool,
    pub(super) stretch_sky: bool,
    pub(super) dynamic_sky: bool,
    pub(super) gamma: u8,
    pub(super) shown_text: ShownText,
    pub(super) accessibility: Accessibility,
    pub(super) dev: DevSettings,
    pub(super) free_flight: bool,
    pub(super) freeze: bool,
    pub(super) player_name: String,
    pub(super) bindings: Bindings,
    pub(super) binding_capture: Option<Action>,
    /// The player name being typed.
    pub(super) name_edit: Option<String>,
    pub(super) compatibility: redlink_definitions::CompatibilityFlags,
    pub(super) ghost_monsters: bool,
    category: Entry,
    parent_selection: Option<(usize, usize)>,
    selection: usize,
    first_visible: usize,
}

impl OptionsMenu {
    pub(super) fn sound_selection(&self) -> (&'static str, usize) {
        (self.category.label(), self.selection)
    }

    /// Whether the selected row is a slider that Left and Right step, rather
    /// than a switch. Source: `M_Responder`, status 2 items.
    pub(super) fn selected_is_slider(&self) -> bool {
        matches!(
            self.selected_entry(),
            Some(Entry::Setting(_, setting))
                if self.switch(setting).is_none()
                    && self.adjust(setting, true, false).is_some()
        )
    }

    pub(super) fn new(pictures: &ScreenPictures, font: ScreenFont) -> Self {
        let settings = RedlinkSettings::default();
        Self {
            classic: ClassicOptions::new(pictures, font.clone()),
            page: OptionsPage::new(pictures, font),
            messages_on: true,
            screen_blocks: 10,
            mouse_sensitivity: 5,
            volumes: [100; 3],
            field_of_view_degrees:
                redlink_render::DEFAULT_FIELD_OF_VIEW_DEGREES,
            #[cfg(not(target_arch = "wasm32"))]
            window_size: WindowSize::default(),
            always_run: false,
            always_allow_fists: false,
            mouselook: true,
            lookstrafe: false,
            double_click_use: false,
            confirm_quicksave: true,
            invert_mouse: false,
            screen_melt: true,
            vsync: true,
            stretch_sky: false,
            dynamic_sky: false,
            gamma: 0,
            shown_text: settings.shown_text,
            accessibility: settings.accessibility,
            dev: settings.dev,
            free_flight: false,
            freeze: false,
            player_name: settings.player_name,
            bindings: Bindings::default(),
            binding_capture: None,
            name_edit: None,
            compatibility: redlink_definitions::CompatibilityFlags::DEFAULT,
            ghost_monsters: true,
            category: OPTIONS,
            parent_selection: None,
            selection: 0,
            first_visible: 0,
        }
    }
}

impl OptionsMenu {
    const fn entries(&self) -> &'static [Entry] {
        match self.category {
            Entry::Category(_, entries) => entries,
            _ => &[],
        }
    }

    fn layout(&self) -> OptionsLayout {
        match self.category.label() {
            keybindings::LABEL => OptionsLayout::WideWithNotice,
            COMPATIBILITY_LABEL | PLAYER_LABEL | accessibility::LABEL => {
                OptionsLayout::Wide
            }
            _ => OptionsLayout::Narrow,
        }
    }

    fn visible_rows(&self) -> usize {
        self.layout().visible_rows()
    }

    fn selectable(&self, row: usize) -> bool {
        self.entries().get(row).copied().is_some_and(Entry::selectable)
    }

    /// Selects `row` and shows it with any heading above it.
    fn select(&mut self, row: usize) {
        self.selection = row;
        let top = (0..row)
            .rev()
            .find(|&above| self.selectable(above))
            .map_or(0, |above| above + 1);
        self.first_visible = self
            .first_visible
            .clamp((row + 1).saturating_sub(self.visible_rows()), top);
    }

    pub(super) fn move_selection(&mut self, forward: bool) {
        let count = self.entries().len();
        let next = (1..=count)
            .map(|step| {
                if forward {
                    (self.selection + step) % count
                } else {
                    (self.selection + count - step) % count
                }
            })
            .find(|&row| self.selectable(row));
        if let Some(row) = next {
            self.select(row);
        }
    }

    fn max_scroll(&self) -> usize {
        self.entries().len().saturating_sub(self.visible_rows())
    }

    fn scroll_to(&mut self, first: usize) {
        let first = first.min(self.max_scroll());
        self.first_visible = first;
        let last = first + self.visible_rows() - 1;
        let nearest = self.selection.clamp(first, last);
        self.selection = (nearest..=last)
            .chain((first..nearest).rev())
            .find(|&row| self.selectable(row))
            .unwrap_or(nearest);
    }

    /// Whether an on or off `setting` is on, and the action that toggles it.
    fn switch(&self, setting: Setting) -> Option<(bool, MenuAction)> {
        Some(match setting {
            Setting::AlwaysAllowFists => {
                (self.always_allow_fists, MenuAction::ToggleAlwaysAllowFists)
            }
            Setting::AlwaysRun => {
                (self.always_run, MenuAction::ToggleAlwaysRun)
            }
            Setting::DoubleClickUse => {
                (self.double_click_use, MenuAction::ToggleDoubleClickUse)
            }
            Setting::ConfirmQuicksave => {
                (self.confirm_quicksave, MenuAction::ToggleConfirmQuicksave)
            }
            Setting::Lookstrafe => {
                (self.lookstrafe, MenuAction::ToggleLookstrafe)
            }
            Setting::Mouselook => (self.mouselook, MenuAction::ToggleMouselook),
            Setting::InvertMouse => {
                (self.invert_mouse, MenuAction::ToggleInvertMouse)
            }
            Setting::Messages => (self.messages_on, MenuAction::ToggleMessages),
            Setting::ScreenMelt => {
                (self.screen_melt, MenuAction::ToggleScreenMelt)
            }
            Setting::Vsync => (self.vsync, MenuAction::ToggleVsync),
            Setting::DynamicSky => {
                (self.dynamic_sky, MenuAction::ToggleDynamicSky)
            }
            Setting::StretchSky => {
                (self.stretch_sky, MenuAction::ToggleStretchSky)
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::WindowSize => return None,
            Setting::ShowText(option) => {
                (self.shown_text.shows(option), MenuAction::ToggleText(option))
            }
            Setting::Compatibility(option) => (
                self.compatibility_value(option),
                MenuAction::ToggleCompatibility(option),
            ),
            Setting::Accessibility(option) => {
                let on = self.accessibility.switch(option)?;
                (on, MenuAction::ChangeAccessibility { option, increase: !on })
            }
            #[cfg(feature = "devtools")]
            Setting::Dev(option) => {
                let on = match option {
                    DevOption::FreeFlight => self.free_flight,
                    DevOption::Freeze => self.freeze,
                    DevOption::ShowPosition => self.dev.show_position,
                    DevOption::RendererInfo => self.dev.renderer_info,
                    DevOption::ShowWorldTics => self.dev.show_world_tics,
                    DevOption::HideWeapon => self.dev.hide_weapon,
                    DevOption::DoubleEscapeQuits => {
                        self.dev.double_escape_quits
                    }
                };
                (on, MenuAction::ToggleDev(option))
            }
            _ => return None,
        })
    }

    fn value(&self, setting: Setting) -> String {
        if let Some((on, _)) = self.switch(setting) {
            return on_off(on);
        }
        match setting {
            Setting::FieldOfView => {
                format!("{:.0}", self.field_of_view_degrees)
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::WindowSize => self.window_size.label(),
            Setting::Volume(volume) => {
                format!(
                    "{}%",
                    self.volumes.get(volume as usize).copied().unwrap_or(100)
                )
            }
            Setting::Gamma if self.gamma == 0 => on_off(false),
            Setting::Gamma => self.gamma.to_string(),
            Setting::HudSize => self.screen_blocks.to_string(),
            Setting::PlayerName => match &self.name_edit {
                Some(edit) => drawable(edit) + "_",
                None => drawable(&self.player_name),
            },
            Setting::MouseSensitivity => self.mouse_sensitivity.to_string(),
            Setting::Accessibility(option) => self.accessibility.value(option),
            _ => String::new(),
        }
    }

    fn compatibility_value(&self, option: CompatibilityOption) -> bool {
        let mut flags = self.compatibility;
        option.flag_mut(&mut flags).map_or(self.ghost_monsters, |flag| *flag)
    }

    fn adjust(
        &self,
        setting: Setting,
        increase: bool,
        activate: bool,
    ) -> Option<MenuAction> {
        if let Some((on, toggle)) = self.switch(setting) {
            return (activate || on != increase).then_some(toggle);
        }
        match setting {
            Setting::Volume(volume) => {
                Some(MenuAction::ChangeVolume { volume, increase })
            }
            Setting::FieldOfView => {
                Some(MenuAction::ChangeFieldOfView { wider: increase })
            }
            Setting::Gamma => {
                Some(MenuAction::ChangeGamma { brighter: increase })
            }
            Setting::HudSize => {
                Some(MenuAction::ChangeScreenSize { larger: increase })
            }
            Setting::MouseSensitivity => {
                Some(MenuAction::ChangeMouseSensitivity { faster: increase })
            }
            #[cfg(not(target_arch = "wasm32"))]
            Setting::WindowSize => {
                Some(MenuAction::ChangeWindowSize { larger: increase })
            }
            Setting::Accessibility(option) => {
                Some(MenuAction::ChangeAccessibility { option, increase })
            }
            _ => None,
        }
    }

    /// Edits the name being typed: Enter keeps it and Escape drops it.
    pub(super) fn name_key(
        &mut self,
        key: Option<KeyCode>,
        text: Option<&str>,
    ) -> Option<MenuAction> {
        match key {
            Some(KeyCode::Enter | KeyCode::NumpadEnter) => {
                return self.finish_name();
            }
            Some(KeyCode::Escape) => self.name_edit = None,
            Some(KeyCode::Backspace) => {
                self.name_edit.as_mut()?.pop();
            }
            _ => {
                let edit = self.name_edit.as_mut()?;
                let room =
                    PLAYER_NAME_LENGTH.saturating_sub(edit.chars().count());
                edit.extend(
                    text?
                        .chars()
                        .filter(|character| !character.is_control())
                        .take(room),
                );
            }
        }
        None
    }

    /// Ends typing; a blank name keeps the one before.
    pub(super) fn finish_name(&mut self) -> Option<MenuAction> {
        player_name(&self.name_edit.take()?).map(MenuAction::SetPlayerName)
    }

    fn selected_entry(&self) -> Option<Entry> {
        self.entries().get(self.selection).copied()
    }

    /// What the page shows of the category, with the selection in view.
    fn contents(&self) -> OptionsContents<'static> {
        let layout = self.layout();
        let rows = self
            .entries()
            .iter()
            .skip(self.first_visible)
            .take(layout.visible_rows())
            .map(|&entry| OptionsRow {
                label: entry.label(),
                value: self.entry_value(entry),
                heading: matches!(entry, Entry::Heading(_)),
            })
            .collect();
        let description = if self.category.label() == keybindings::LABEL {
            keybindings::NOTICE
        } else {
            self.selected_description()
        };
        OptionsContents {
            title: self.category.label(),
            title_picture: self.parent_selection.is_none(),
            layout,
            rows,
            selected: self.selection - self.first_visible,
            scroll: self.first_visible,
            max_scroll: self.max_scroll(),
            description,
        }
    }

    fn entry_value(&self, entry: Entry) -> String {
        match entry {
            Entry::Setting(_, setting) => self.value(setting),
            _ => {
                keybindings::value(entry, &self.bindings, self.binding_capture)
            }
        }
    }

    /// What the selected setting does, or nothing.
    fn selected_description(&self) -> &'static str {
        match self.selected_entry() {
            Some(Entry::Setting(_, setting)) => {
                description(setting).unwrap_or_default()
            }
            _ => "",
        }
    }
}

impl DoomMenu {
    pub(super) fn open_sound_volume(&mut self) {
        self.open_options();
        self.options.category = SOUND_VOLUME;
    }

    pub(super) fn open_options(&mut self) {
        self.options.category = OPTIONS;
        self.options.parent_selection = None;
        self.options.first_visible = 0;
        self.options.select(0);
        self.page = DoomMenuPage::Options;
    }

    pub(super) fn options_key(&mut self, key: KeyCode) -> Option<MenuAction> {
        let options = &mut self.options;
        match key {
            KeyCode::Escape | KeyCode::Backspace => {
                if let Some((selection, first_visible)) =
                    options.parent_selection.take()
                {
                    options.category = OPTIONS;
                    options.selection = selection;
                    options.first_visible = first_visible;
                } else {
                    self.page = DoomMenuPage::Main;
                }
            }
            KeyCode::ArrowUp => options.move_selection(false),
            KeyCode::ArrowDown => options.move_selection(true),
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                if let Some(Entry::Setting(_, setting)) =
                    options.selected_entry()
                {
                    return options.adjust(
                        setting,
                        key == KeyCode::ArrowRight,
                        false,
                    );
                }
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                return self.choose_option();
            }
            _ => {}
        }
        None
    }

    pub(super) fn option_at(&self, point: [f32; 2]) -> Option<usize> {
        let index =
            self.options.first_visible + self.options.layout().row_at(point)?;
        self.options.selectable(index).then_some(index)
    }

    pub(super) fn scroll_options(&mut self, forward: bool) {
        let options = &mut self.options;
        options.scroll_to(if forward {
            options.first_visible + 1
        } else {
            options.first_visible.saturating_sub(1)
        });
    }

    pub(super) fn click_scrollbar(&mut self, point: [f32; 2]) -> bool {
        let options = &mut self.options;
        let max_scroll = options.max_scroll();
        let Some(first) =
            options.page.scroll_at(point, max_scroll, self.viewport_width)
        else {
            return false;
        };
        options.scroll_to(first);
        true
    }

    pub(super) fn select_option(&mut self, row: usize) {
        self.options.select(row);
    }

    pub(super) fn choose_option(&mut self) -> Option<MenuAction> {
        let options = &mut self.options;
        match options.selected_entry()? {
            entry @ Entry::Category(..) => {
                options.parent_selection =
                    Some((options.selection, options.first_visible));
                options.category = entry;
                let first = (0..options.entries().len())
                    .find(|&row| options.selectable(row));
                options.select(first.unwrap_or_default());
                None
            }
            Entry::Setting(_, Setting::PlayerName) => {
                options.name_edit = Some(options.player_name.clone());
                None
            }
            Entry::Action(_, action) => Some(MenuAction::BeginRebind(action)),
            Entry::Setting(_, setting) => options.adjust(setting, true, true),
            _ => None,
        }
    }

    pub(super) fn append_options_sprites(
        &mut self,
        output: &mut Vec<ScreenSprite>,
    ) {
        let options = &mut self.options;
        let contents = options.contents();
        options.page.append_sprites(&contents, self.viewport_width, output);
    }
}

/// How many categories the Options page lists.
#[cfg(all(test, feature = "devtools"))]
pub(super) const fn category_count() -> usize {
    CATEGORIES.len()
}

/// Whether the selected setting is described below the list.
#[cfg(all(test, feature = "devtools"))]
pub(super) fn has_description(options: &OptionsMenu) -> bool {
    !options.selected_description().is_empty()
}

/// `text` with a question mark for each character the font cannot have.
fn drawable(text: &str) -> String {
    text.chars()
        .map(|character| if character.is_ascii() { character } else { '?' })
        .collect()
}

fn on_off(enabled: bool) -> String {
    if enabled { "ON" } else { "OFF" }.to_owned()
}

fn description(setting: Setting) -> Option<&'static str> {
    match setting {
        Setting::AlwaysAllowFists => Some(
            "Press weapon slot 1 to switch between fists and the chainsaw without berserk.",
        ),
        Setting::Lookstrafe => {
            Some("Moving the mouse left or right strafes instead of turning.")
        }
        Setting::DoubleClickUse => Some(
            "Double-click a mouse button bound to Move Forward or Hold to Strafe to Use.",
        ),
        Setting::ShowText(TextOption::Speed) => Some(
            "In map units per second. Only the status bars of some WADs can show it.",
        ),
        Setting::ShowText(TextOption::LastCommands) => Some(
            "What you pressed last. Only the status bars of some WADs can show it.",
        ),
        Setting::DynamicSky => Some(
            "Raises the skyline of tall sky textures. Stretch Sky overrides this.",
        ),
        #[cfg(not(target_arch = "wasm32"))]
        Setting::WindowSize => Some(
            "Choose a preset size. Use the title bar to maximize or restore.",
        ),
        Setting::ConfirmQuicksave => {
            Some("Quicksave and quickload ask before they act.")
        }
        Setting::Compatibility(option) => {
            Some(compatibility_description(option))
        }
        Setting::Accessibility(option) => {
            Some(accessibility::description(option))
        }
        #[cfg(feature = "devtools")]
        Setting::Dev(option) => Some(dev::description(option)),
        _ => None,
    }
}

fn compatibility_description(option: CompatibilityOption) -> &'static str {
    use CompatibilityOption as Option;
    match option {
        Option::GhostMonsters => {
            "Arch-viles can raise crushed corpses as ghosts with zero size. Never on Boom maps."
        }
        Option::BlockmapHitscanMisses => {
            "Hitscans can miss actors centered outside blocks crossed by the shot."
        }
        Option::BlocklinkMisses => {
            "Moving bodies can walk into wide monsters centered more than one block away."
        }
        Option::InfinitelyTallThings => {
            "Actors block each other at any height, including across floors."
        }
        Option::SkyDuringInvulnerability => {
            "The sky keeps its normal colors while invulnerability changes the rest of the view."
        }
        Option::HallOfMirrors => {
            "Where the map draws nothing, the view keeps what earlier frames left there."
        }
        Option::PositiveMovesSplitOnly => {
            "Only fast eastward and northward moves are split into steps."
        }
        Option::MonsterTelefragsMap30 => {
            "On MAP30, teleporting monsters and monsters spawned by boss cubes can kill whoever occupies their destination."
        }
        Option::LostSoulLimit => {
            "Pain elementals stop spawning Lost Souls when the map already holds more than twenty. Never on Boom maps."
        }
        Option::SoundsCutOnRemoval => {
            "Removing an actor stops its sound at once. Off, the sound plays on from the actor's last position."
        }
        Option::SlideAgainstExtendedLines
        | Option::CorpsesSlideOffSteps
        | Option::ShotsThroughPlanes => "",
    }
}

/// The view size one slider step from `blocks`, kept within the slider, which
/// ends at `largest`.
pub(crate) fn next_screen_blocks(blocks: u8, larger: bool, largest: u8) -> u8 {
    let step = if larger {
        blocks.saturating_add(1)
    } else {
        blocks.saturating_sub(1)
    };
    step.clamp(*SCREEN_BLOCKS.start(), largest)
}

/// The gamma correction level one step from `level`, wrapping at both ends.
pub(crate) const fn next_gamma(level: u8, brighter: bool) -> u8 {
    let step = if brighter { 1 } else { GAMMA_LEVELS - 1 };
    (level + step) % GAMMA_LEVELS
}

#[cfg(test)]
mod tests;
