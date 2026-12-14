//! Redlink’s Options menu and the retained classic Options layout.

mod accessibility;
#[cfg(feature = "devtools")]
mod dev;
mod keybindings;

#[cfg(test)]
pub(crate) use keybindings::listed_keys;

use redlink_definitions::menu_text::OPTION_ITEM_LABELS;
use redlink_input::Action;
use redlink_render::{GAMMA_LEVELS, ScreenShade, ScreenSprite};
use redlink_resources::LumpName;
use winit::keyboard::KeyCode;

use super::layout::append_picture;
use super::{DoomMenu, DoomMenuPage, ITEM_STEP, MenuAction};
use crate::accessibility::{Accessibility, AccessibilityOption};
use crate::screen::{ScreenFont, ScreenPicture, ScreenPictures};
#[cfg(feature = "devtools")]
use crate::settings::DevOption;
use crate::settings::{
    DevSettings, PLAYER_NAME_LENGTH, RedlinkSettings, ShownText, TextOption,
    player_name,
};
use crate::ui::{ScreenUi, ScreenUiId};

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
const MESSAGES: usize = 1;
const DETAIL: usize = 2;
const SCREEN_SIZE: usize = 3;
const MOUSE_SENSITIVITY: usize = 5;
const LIST_LEFT: f32 = 68.0;
const VALUE_RIGHT: f32 = 249.0;
const WIDE_LABEL_LEFT: f32 = 32.0;
const WIDE_VALUE_RIGHT: f32 = 280.0;
const LIST_TOP: f32 = 25.0;
const ROW_STEP: f32 = 7.0;
const VISIBLE_ROWS: usize = 22;
/// Leaves room for the notice under the Keybindings rows.
const VISIBLE_KEYBINDINGS: usize = 19;
/// How far a heading stands out to the left of its rows.
const HEADING_OUTDENT: f32 = 12.0;
const LIST_RIGHT: f32 = 263.0;
const SCREEN_HEIGHT: u16 = 200;
const DESCRIPTION_WIDTH: f32 = 272.0;
const DESCRIPTION_BOTTOM: f32 = 184.0;
const DESCRIPTION_LINE_STEP: f32 = 8.0;
const SCROLLBAR_TRACK: &str = "DOORTRAK";
const SCROLLBAR_THUMB: &str = "M_THERMO";
const SELECTED_SHADE: ScreenShade = ScreenShade::GoldTranslation;
const TITLE_CENTER: [f32; 2] = [160.0, 5.0];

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
    FieldOfView,
    AlwaysRun,
    Mouselook,
    InvertMouse,
    Messages,
    ScreenMelt,
    Vsync,
    StretchSky,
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
];

const FIELD_OF_VIEW: Entry =
    Entry::Setting("Field of View", Setting::FieldOfView);
const ALWAYS_RUN: Entry = Entry::Setting("Always Run", Setting::AlwaysRun);
const SHOW_MESSAGES: Entry = Entry::Setting("Messages", Setting::Messages);
const SCREEN_MELT: Entry = Entry::Setting("Screen Melt", Setting::ScreenMelt);
const VSYNC: Entry = Entry::Setting("Vertical Sync", Setting::Vsync);
const STRETCH_SKY: Entry = Entry::Setting("Stretch Sky", Setting::StretchSky);
const GAMMA: Entry = Entry::Setting("Gamma Correction", Setting::Gamma);
const HUD_SIZE: Entry = Entry::Setting("HUD Size", Setting::HudSize);
const MOUSE_SPEED: Entry =
    Entry::Setting("Mouse Sensitivity", Setting::MouseSensitivity);
const MOUSELOOK: Entry = Entry::Setting("Mouselook", Setting::Mouselook);
const INVERT_MOUSE: Entry =
    Entry::Setting("Invert Mouse", Setting::InvertMouse);
const SHOW_FPS: Entry =
    Entry::Setting("Show FPS", Setting::ShowText(TextOption::Fps));
const SHOW_MAP_STATS: Entry =
    Entry::Setting("Show Stats", Setting::ShowText(TextOption::MapStats));
const SHOW_MAP_TITLE: Entry =
    Entry::Setting("Show Map Title", Setting::ShowText(TextOption::MapTitle));
const PLAYER_NAME: Entry = Entry::Setting("Player Name", Setting::PlayerName);
const CATEGORIES: &[Entry] = &[
    Entry::Category("General Settings", &[SHOW_MESSAGES]),
    Entry::Category(keybindings::LABEL, keybindings::ROWS),
    Entry::Category("Mouse Controls", &[MOUSE_SPEED, MOUSELOOK, INVERT_MOUSE]),
    Entry::Category("Controller Setup", &[Entry::ComingSoon]),
    Entry::Category("Gameplay", &[ALWAYS_RUN]),
    Entry::Category(COMPATIBILITY_LABEL, COMPATIBILITY),
    Entry::Category(
        "Display Options",
        &[FIELD_OF_VIEW, SCREEN_MELT, STRETCH_SKY],
    ),
    Entry::Category("Video Settings", &[GAMMA, VSYNC]),
    Entry::Category("Audio Settings", &[Entry::ComingSoon]),
    Entry::Category("Automap Display", &[SHOW_MAP_STATS, SHOW_MAP_TITLE]),
    Entry::Category("HUD Settings", &[HUD_SIZE, SHOW_MESSAGES, SHOW_FPS]),
    Entry::Category(accessibility::LABEL, accessibility::ROWS),
    Entry::Category(PLAYER_LABEL, &[PLAYER_NAME]),
    #[cfg(feature = "devtools")]
    Entry::Category(dev::LABEL, dev::ROWS),
];
const OPTIONS: Entry = Entry::Category("Options", CATEGORIES);

/// The screen sizes the slider spans, as view blocks.
const SCREEN_BLOCKS: std::ops::RangeInclusive<u8> = 3..=11;
const MOUSE_STEPS: u8 = 10;
const THERMOMETER_NAMES: [&str; 4] =
    ["M_THERML", "M_THERMM", "M_THERMR", SCROLLBAR_THUMB];
const LEFT: f32 = 60.0;
const TOP: f32 = 37.0;
const TITLE: [f32; 2] = [108.0, 15.0];
const MESSAGES_VALUE_X: f32 = LEFT + 120.0;
const DETAIL_VALUE_X: f32 = LEFT + 175.0;

pub(super) const PICTURE_NAMES: [&str; 16] = [
    "M_OPTTTL",
    "M_ENDGAM",
    "M_MESSG",
    "M_DETAIL",
    "M_SCRNSZ",
    "M_MSENS",
    "M_SVOL",
    "M_MSGON",
    "M_MSGOFF",
    "M_GDHIGH",
    "M_GDLOW",
    "M_THERML",
    "M_THERMM",
    "M_THERMR",
    SCROLLBAR_THUMB,
    SCROLLBAR_TRACK,
];

/// One selectable row, with its picture or fallback label.
struct OptionRow {
    #[allow(dead_code, reason = "used by the retained original Options page")]
    hotkey: KeyCode,
    picture: Option<ScreenPicture>,
    label: &'static str,
    label_id: ScreenUiId,
}

pub(super) struct OptionsMenu {
    title: Option<ScreenPicture>,
    rows: [Option<OptionRow>; 8],
    messages_values: [Option<ScreenPicture>; 2],
    detail_values: [Option<ScreenPicture>; 2],
    /// The left end, middle, right end and dot.
    thermometer: Option<[ScreenPicture; 4]>,
    scrollbar_track: Option<ScreenPicture>,
    scrollbar_thumb: Option<ScreenPicture>,
    selected: usize,
    pub(super) messages_on: bool,
    high_detail: bool,
    pub(super) screen_blocks: u8,
    pub(super) mouse_sensitivity: u8,
    pub(super) field_of_view_degrees: f32,
    pub(super) always_run: bool,
    pub(super) mouselook: bool,
    pub(super) invert_mouse: bool,
    pub(super) screen_melt: bool,
    pub(super) vsync: bool,
    pub(super) stretch_sky: bool,
    pub(super) gamma: u8,
    pub(super) shown_text: ShownText,
    pub(super) accessibility: Accessibility,
    pub(super) dev: DevSettings,
    pub(super) free_flight: bool,
    pub(super) freeze: bool,
    pub(super) player_name: String,
    /// The player name being typed.
    pub(super) name_edit: Option<String>,
    pub(super) compatibility: redlink_definitions::CompatibilityFlags,
    pub(super) ghost_monsters: bool,
    category: Entry,
    parent_selection: Option<(usize, usize)>,
    selection: usize,
    first_visible: usize,
    ui: ScreenUi,
    text_scale: f32,
    title_id: ScreenUiId,
    pointer_id: ScreenUiId,
    row_ids: [(ScreenUiId, ScreenUiId); VISIBLE_ROWS],
    /// The wrapped descriptions of the settings that have one.
    descriptions: Vec<(Setting, Vec<String>)>,
    keybindings_notice: Vec<String>,
    description_ids: Vec<ScreenUiId>,
}

impl OptionsMenu {
    pub(super) fn new(
        pictures: &ScreenPictures,
        fallback: &mut ScreenUi,
        font: ScreenFont,
    ) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let mut labels = OPTION_ITEM_LABELS.into_iter();
        let rows = ROWS.map(|row| {
            let (name, hotkey) = row?;
            let label = labels.next().unwrap_or_default();
            let label_id = fallback.add(label, [LEFT, TOP]);
            let _ = fallback.set_visible(label_id, false);
            Some(OptionRow { hotkey, picture: picture(name), label, label_id })
        });
        let settings = RedlinkSettings::default();
        let text_scale = ROW_STEP / (font.cap_height().max(1.0) + 1.0);
        let mut ui = ScreenUi::new(font.clone());
        ui.set_scale([text_scale; 2]);
        let text_position = |[x, y]: [f32; 2]| [x / text_scale, y / text_scale];
        let title_id = ui.add_centered("", text_position(TITLE_CENTER));
        let pointer_id =
            ui.add(">", text_position([LIST_LEFT - 12.0, LIST_TOP]));
        ui.set_text_shade(pointer_id, SELECTED_SHADE);
        let row_ids = std::array::from_fn(|row| {
            let y = row_y(row);
            (
                ui.add("", text_position([LIST_LEFT, y])),
                ui.add_right_aligned("", text_position([VALUE_RIGHT, y])),
            )
        });
        let descriptions = CATEGORIES
            .iter()
            .flat_map(|category| match category {
                Entry::Category(_, entries) => *entries,
                _ => &[],
            })
            .filter_map(|entry| {
                let Entry::Setting(_, setting) = *entry else { return None };
                let text = description(setting)?;
                let lines = font.wrap(text, DESCRIPTION_WIDTH);
                Some((setting, lines))
            })
            .collect::<Vec<_>>();
        let keybindings_notice =
            font.wrap(keybindings::NOTICE, DESCRIPTION_WIDTH);
        let description_capacity = descriptions
            .iter()
            .map(|(_, lines)| lines)
            .chain([&keybindings_notice])
            .map(Vec::len)
            .max()
            .unwrap_or_default();
        let description_ids = (0..description_capacity)
            .map(|_| {
                let id = ui.add_centered("", text_position([160.0, 0.0]));
                let _ = ui.set_visible(id, false);
                id
            })
            .collect();
        Self {
            title: picture("M_OPTTTL"),
            rows,
            messages_values: [picture("M_MSGOFF"), picture("M_MSGON")],
            detail_values: [picture("M_GDLOW"), picture("M_GDHIGH")],
            thermometer: THERMOMETER_NAMES
                .map(picture)
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .and_then(|pictures| pictures.try_into().ok()),
            scrollbar_track: picture(SCROLLBAR_TRACK),
            scrollbar_thumb: picture(SCROLLBAR_THUMB),
            selected: 0,
            messages_on: true,
            high_detail: true,
            screen_blocks: 10,
            mouse_sensitivity: 5,
            field_of_view_degrees:
                redlink_render::DEFAULT_FIELD_OF_VIEW_DEGREES,
            always_run: false,
            mouselook: true,
            invert_mouse: false,
            screen_melt: true,
            vsync: true,
            stretch_sky: false,
            gamma: 0,
            shown_text: settings.shown_text,
            accessibility: settings.accessibility,
            dev: settings.dev,
            free_flight: false,
            freeze: false,
            player_name: settings.player_name,
            name_edit: None,
            compatibility: redlink_definitions::CompatibilityFlags::DEFAULT,
            ghost_monsters: true,
            category: OPTIONS,
            parent_selection: None,
            selection: 0,
            first_visible: 0,
            ui,
            text_scale,
            title_id,
            pointer_id,
            row_ids,
            descriptions,
            keybindings_notice,
            description_ids,
        }
    }

    fn rows(&self) -> impl Iterator<Item = (usize, &OptionRow)> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| Some((index, row.as_ref()?)))
    }

    /// The next selectable row after the selection, wrapping, that passes
    /// `accept`.
    #[allow(dead_code, reason = "used by the retained original Options page")]
    fn next_row(
        &self,
        forward: bool,
        accept: impl Fn(&OptionRow) -> bool,
    ) -> Option<usize> {
        let count = self.rows.len();
        (1..=count)
            .map(|step| {
                if forward {
                    (self.selected + step) % count
                } else {
                    (self.selected + count * 2 - step) % count
                }
            })
            .find(|&index| {
                self.rows
                    .get(index)
                    .and_then(Option::as_ref)
                    .is_some_and(&accept)
            })
    }
}

impl OptionsMenu {
    const fn entries(&self) -> &'static [Entry] {
        match self.category {
            Entry::Category(_, entries) => entries,
            _ => &[],
        }
    }

    fn visible_rows(&self) -> usize {
        if self.category.label() == keybindings::LABEL {
            VISIBLE_KEYBINDINGS
        } else {
            VISIBLE_ROWS
        }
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
            Setting::AlwaysRun => {
                (self.always_run, MenuAction::ToggleAlwaysRun)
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
            Setting::StretchSky => {
                (self.stretch_sky, MenuAction::ToggleStretchSky)
            }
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
            Setting::Accessibility(option) => {
                Some(MenuAction::ChangeAccessibility { option, increase })
            }
            _ => None,
        }
    }

    /// Whether the category's rows need the whole page width.
    fn wide(&self) -> bool {
        matches!(
            self.category.label(),
            COMPATIBILITY_LABEL
                | PLAYER_LABEL
                | accessibility::LABEL
                | keybindings::LABEL
        )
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

    fn append_scrollbar(
        &self,
        viewport_width: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        let last = self.max_scroll();
        if last == 0 {
            return;
        }
        let thumb = self
            .scrollbar_thumb
            .filter(|picture| scrollbar_fits(*picture, viewport_width));
        let Some(thumb) = thumb else { return };
        let right = scrollbar_right(viewport_width);
        let left = right - f32::from(thumb.width);
        if let Some(track) = self.scrollbar_track.filter(|picture| {
            picture.width > 0 && (1..=SCREEN_HEIGHT).contains(&picture.height)
        }) {
            for y in (0..SCREEN_HEIGHT).step_by(usize::from(track.height)) {
                output.push(ScreenSprite {
                    image: track.image,
                    position: [left, f32::from(y)],
                    scale: [1.0, 1.0],
                    shade: ScreenShade::Plain,
                    framed: false,
                });
            }
        }
        let progress = self.first_visible.min(last) as f32 / last as f32;
        let y = (f32::from(SCREEN_HEIGHT - thumb.height) * progress).round();
        append_picture(
            Some(thumb),
            [left + f32::from(thumb.offset[0]), y + f32::from(thumb.offset[1])],
            output,
        );
    }
}

impl DoomMenu {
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
        let wide = self.options.wide();
        let left = if wide { WIDE_LABEL_LEFT - 12.0 } else { LIST_LEFT - 12.0 };
        let right = if wide { WIDE_VALUE_RIGHT + 12.0 } else { LIST_RIGHT };
        if !(left..right).contains(&point[0]) {
            return None;
        }
        (0..self.options.visible_rows()).find_map(|row| {
            let index = self.options.first_visible + row;
            (self.options.selectable(index)
                && super::layout::row_hit(point, row_y(row), ROW_STEP))
            .then_some(index)
        })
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
        let last = options.max_scroll();
        if last == 0 {
            return false;
        }
        let Some(thumb) = options
            .scrollbar_thumb
            .filter(|picture| scrollbar_fits(*picture, self.viewport_width))
        else {
            return false;
        };
        let right = scrollbar_right(self.viewport_width);
        if !(right - f32::from(thumb.width)..right).contains(&point[0])
            || !super::layout::row_hit(point, 0.0, f32::from(SCREEN_HEIGHT))
        {
            return false;
        }
        let travel = f32::from((SCREEN_HEIGHT - thumb.height).max(1));
        let progress = ((point[1] - f32::from(thumb.height) * 0.5) / travel)
            .clamp(0.0, 1.0);
        options.scroll_to((progress * last as f32).round() as usize);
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
            Entry::Setting(_, setting) => options.adjust(setting, true, true),
            _ => None,
        }
    }

    pub(super) fn append_options_sprites(
        &mut self,
        output: &mut Vec<ScreenSprite>,
    ) {
        self.append_options_background(output);
        let options = &mut self.options;
        let title_picture = options.parent_selection.is_none()
            && options.title.is_some_and(|picture| {
                append_picture(
                    Some(picture),
                    [
                        TITLE_CENTER[0] - f32::from(picture.width) * 0.5
                            + f32::from(picture.offset[0]),
                        TITLE_CENTER[1] + f32::from(picture.offset[1]),
                    ],
                    output,
                )
            });
        let _ = options.ui.set_text(options.title_id, options.category.label());
        let _ = options.ui.set_visible(options.title_id, !title_picture);
        let entries = options.entries();
        let visible_rows = options.visible_rows();
        let wide = options.wide();
        let label_x = if wide { WIDE_LABEL_LEFT } else { LIST_LEFT };
        let value_x = if wide { WIDE_VALUE_RIGHT } else { VALUE_RIGHT };
        for (row, (label, value)) in options.row_ids.into_iter().enumerate() {
            let entry = entries
                .get(options.first_visible + row)
                .copied()
                .filter(|_| row < visible_rows);
            let text = match entry {
                Some(Entry::Setting(_, setting)) => options.value(setting),
                Some(entry) => keybindings::value(entry),
                None => String::new(),
            };
            let left = match entry {
                Some(Entry::Heading(_)) => label_x - HEADING_OUTDENT,
                _ => label_x,
            };
            let position = |x: f32, y: f32| {
                [x / options.text_scale, y / options.text_scale]
            };
            let _ = options.ui.set_position(label, position(left, row_y(row)));
            let _ =
                options.ui.set_position(value, position(value_x, row_y(row)));
            let shade = if options.first_visible + row == options.selection {
                SELECTED_SHADE
            } else {
                ScreenShade::Plain
            };
            options.ui.set_text_shade(label, shade);
            options.ui.set_text_shade(value, shade);
            let _ = options.ui.set_visible(label, entry.is_some());
            let _ = options.ui.set_text(label, entry.map_or("", Entry::label));
            let _ = options.ui.set_visible(value, !text.is_empty());
            let _ = options.ui.set_text(value, &text);
        }
        let lines = if options.category.label() == keybindings::LABEL {
            options.keybindings_notice.as_slice()
        } else {
            described(&options.descriptions, options.selected_entry())
        };
        let description_height = lines.len() as f32 * DESCRIPTION_LINE_STEP;
        let description_top = DESCRIPTION_BOTTOM - description_height;
        for (line, id) in options.description_ids.iter().copied().enumerate() {
            let text = lines.get(line).map_or("", String::as_str);
            let _ = options.ui.set_text(id, text);
            let _ = options.ui.set_position(
                id,
                [
                    160.0 / options.text_scale,
                    (description_top + line as f32 * DESCRIPTION_LINE_STEP)
                        / options.text_scale,
                ],
            );
            let _ = options.ui.set_visible(id, !text.is_empty());
        }
        let _ = options.ui.set_visible(options.pointer_id, !entries.is_empty());
        let _ = options.ui.set_position(
            options.pointer_id,
            [
                (label_x - 12.0) / options.text_scale,
                row_y(options.selection - options.first_visible)
                    / options.text_scale,
            ],
        );
        options.ui.append_sprites(output);
        options.append_scrollbar(self.viewport_width, output);
    }

    #[allow(dead_code, reason = "retained original Doom Options page")]
    pub(super) fn append_classic_options_sprites(
        &mut self,
        output: &mut Vec<ScreenSprite>,
    ) {
        self.hide_main_fallback();
        let options = &self.options;
        append_picture(options.title, TITLE, output);
        for (index, row) in options.rows() {
            let origin = [LEFT, option_y(index)];
            let drawn = append_picture(row.picture, origin, output);
            let label = match index {
                MESSAGES => {
                    fallback_value(row.label, options.messages_on, "ON", "OFF")
                }
                DETAIL => fallback_value(
                    row.label,
                    options.high_detail,
                    "HIGH",
                    "LOW",
                ),
                SCREEN_SIZE | MOUSE_SENSITIVITY
                    if options.thermometer.is_none() =>
                {
                    let (value, _) = options.slider(index);
                    format!("{}: {value}", row.label)
                }
                _ => row.label.to_owned(),
            };
            let _ = self.fallback.set_text(row.label_id, &label);
            let _ = self.fallback.set_position(row.label_id, origin);
            let _ = self.fallback.set_visible(row.label_id, !drawn);
        }
        let messages = options
            .messages_values
            .get(usize::from(options.messages_on))
            .copied()
            .flatten();
        append_picture(
            messages,
            [MESSAGES_VALUE_X, option_y(MESSAGES)],
            output,
        );
        let detail = options
            .detail_values
            .get(usize::from(options.high_detail))
            .copied()
            .flatten();
        append_picture(detail, [DETAIL_VALUE_X, option_y(DETAIL)], output);
        if let Some(pictures) = options.thermometer {
            for row in [SCREEN_SIZE, MOUSE_SENSITIVITY] {
                let (dot, steps) = options.slider(row);
                append_thermometer(
                    pictures,
                    option_y(row + 1),
                    dot,
                    steps,
                    output,
                );
            }
        }
        let selected = options.selected;
        self.append_selection_cursor(
            LEFT,
            TOP,
            selected,
            self.cursor_id,
            output,
        );
        self.fallback.append_sprites(output);
        let _ = self.fallback.set_visible(self.cursor_id, false);
        let ids: Vec<_> =
            self.options.rows().map(|(_, row)| row.label_id).collect();
        for id in ids {
            let _ = self.fallback.set_visible(id, false);
        }
    }

    fn append_options_background(&mut self, output: &mut Vec<ScreenSprite>) {
        let Some(flat) = self.options_background else { return };
        let width = f32::from(flat.width.max(1));
        let height = f32::from(flat.height.max(1));
        let left = -(self.viewport_width - 320.0) * 0.5;
        let columns = (self.viewport_width / width).ceil() as usize;
        let rows = (240.0 / height).ceil() as usize;
        for row in 0..rows {
            for column in 0..columns {
                append_picture(
                    Some(flat),
                    [left + column as f32 * width, row as f32 * height],
                    output,
                );
            }
        }
    }
}

fn scrollbar_right(viewport_width: f32) -> f32 {
    (viewport_width + 320.0) * 0.5
}

fn scrollbar_fits(picture: ScreenPicture, viewport_width: f32) -> bool {
    picture.width > 0
        && f32::from(picture.width) <= viewport_width
        && (1..=SCREEN_HEIGHT).contains(&picture.height)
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

/// The wrapped description of `entry`'s setting, or nothing.
fn described(
    descriptions: &[(Setting, Vec<String>)],
    entry: Option<Entry>,
) -> &[String] {
    let Some(Entry::Setting(_, setting)) = entry else { return &[] };
    descriptions
        .iter()
        .find(|(described, _)| *described == setting)
        .map_or(&[], |(_, lines)| lines)
}

fn description(setting: Setting) -> Option<&'static str> {
    match setting {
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
            "Arch-viles can raise crushed corpses as ghosts with zero size."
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
        Option::SlideAgainstExtendedLines
        | Option::CorpsesSlideOffSteps
        | Option::ShotsThroughPlanes => "",
    }
}

impl OptionsMenu {
    /// Switches between high and low detail and returns whether it is now
    /// high. Source: `M_ChangeDetail`.
    pub(super) const fn toggle_detail(&mut self) -> bool {
        self.high_detail = !self.high_detail;
        self.high_detail
    }

    /// The slider's dot position and its number of steps.
    fn slider(&self, row: usize) -> (u8, u8) {
        if row == SCREEN_SIZE {
            let blocks = self
                .screen_blocks
                .clamp(*SCREEN_BLOCKS.start(), *SCREEN_BLOCKS.end());
            (
                blocks - SCREEN_BLOCKS.start(),
                SCREEN_BLOCKS.end() - SCREEN_BLOCKS.start() + 1,
            )
        } else {
            (self.mouse_sensitivity.min(MOUSE_STEPS - 1), MOUSE_STEPS)
        }
    }
}

/// The view size one slider step from `blocks`, kept within the slider.
pub(crate) fn next_screen_blocks(blocks: u8, larger: bool) -> u8 {
    let step = if larger {
        blocks.saturating_add(1)
    } else {
        blocks.saturating_sub(1)
    };
    step.clamp(*SCREEN_BLOCKS.start(), *SCREEN_BLOCKS.end())
}

/// The gamma correction level one step from `level`, wrapping at both ends.
pub(crate) const fn next_gamma(level: u8, brighter: bool) -> u8 {
    let step = if brighter { 1 } else { GAMMA_LEVELS - 1 };
    (level + step) % GAMMA_LEVELS
}

/// A slider: its ends, a middle piece per step, and the dot over the step.
/// Source: `M_DrawThermo`.
fn append_thermometer(
    [left, middle, right, dot]: [ScreenPicture; 4],
    y: f32,
    position: u8,
    steps: u8,
    output: &mut Vec<ScreenSprite>,
) {
    let step_x = |step: u8| LEFT + 8.0 + f32::from(step) * 8.0;
    append_picture(Some(left), [LEFT, y], output);
    for step in 0..steps {
        append_picture(Some(middle), [step_x(step), y], output);
    }
    append_picture(Some(right), [step_x(steps), y], output);
    append_picture(Some(dot), [step_x(position), y], output);
}

fn option_y(row: usize) -> f32 {
    TOP + row as f32 * ITEM_STEP
}

fn row_y(row: usize) -> f32 {
    LIST_TOP + row as f32 * ROW_STEP
}

fn fallback_value(label: &str, on: bool, yes: &str, no: &str) -> String {
    format!("{label}: {}", if on { yes } else { no })
}

#[cfg(test)]
mod tests;
