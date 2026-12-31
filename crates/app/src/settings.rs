//! The player's settings and their limits. `config` keeps them in a file.

use crate::accessibility::Accessibility;
use crate::bindings::Bindings;

const FIELD_OF_VIEW_STEPS: [f32; 5] = [75.0, 90.0, 100.0, 110.0, 120.0];

const WINDOW_RESOLUTIONS: [(u32, u32); 21] = [
    (320, 200),
    (640, 400),
    (960, 600),
    (1280, 800),
    (854, 400),
    (1280, 600),
    (640, 480),
    (800, 600),
    (1024, 768),
    (1280, 960),
    (1600, 1200),
    (2560, 1440),
    (3840, 2160),
    (1440, 900),
    (1920, 1200),
    (2560, 1080),
    (3440, 1440),
    (1280, 1024),
    (1280, 720),
    (1600, 900),
    (1920, 1080),
];

/// A fixed window resolution or a normal window maximized to the work area.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WindowSize {
    Preset { width: u32, height: u32 },
    Maximized,
}

impl Default for WindowSize {
    fn default() -> Self {
        Self::Preset { width: 1280, height: 720 }
    }
}

impl WindowSize {
    pub(crate) fn next(self, larger: bool) -> Self {
        let current = match self {
            Self::Maximized => return Self::default(),
            Self::Preset { width, height } => WINDOW_RESOLUTIONS
                .iter()
                .position(|&(preset_width, preset_height)| {
                    preset_width == width && preset_height == height
                })
                .unwrap_or(0),
        };
        let next = if larger {
            (current + 1) % WINDOW_RESOLUTIONS.len()
        } else {
            (current + WINDOW_RESOLUTIONS.len() - 1) % WINDOW_RESOLUTIONS.len()
        };
        WINDOW_RESOLUTIONS
            .get(next)
            .map_or(self, |&(width, height)| Self::Preset { width, height })
    }

    pub(crate) fn label(self) -> String {
        match self {
            Self::Preset { width, height } => format!("{width}x{height}"),
            Self::Maximized => "Window controls".to_owned(),
        }
    }

    pub(crate) fn from_config(value: &str) -> Option<Self> {
        if value == "maximized" {
            return Some(Self::Maximized);
        }
        let (width, height) = value.split_once('x')?;
        let (width, height) = (width.parse().ok()?, height.parse().ok()?);
        WINDOW_RESOLUTIONS
            .contains(&(width, height))
            .then_some(Self::Preset { width, height })
    }

    pub(crate) fn for_resolution(width: u32, height: u32) -> Option<Self> {
        WINDOW_RESOLUTIONS
            .contains(&(width, height))
            .then_some(Self::Preset { width, height })
    }

    pub(crate) fn config_value(self) -> String {
        match self {
            Self::Preset { width, height } => format!("{width}x{height}"),
            Self::Maximized => "maximized".to_owned(),
        }
    }
}

/// The classic game settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub always_run: bool,
    pub always_allow_fists: bool,
    /// Whether changes of screen melt the old screen away.
    pub screen_melt: bool,
    /// Whether game messages are shown. Source: `showMessages`.
    pub show_messages: bool,
    /// Mouse speed from 0 to 9. Source: `mouseSensitivity`.
    pub mouse_sensitivity: u8,
    /// Whether vertical mouse motion looks up and down.
    pub mouselook: bool,
    pub lookstrafe: bool,
    /// Whether a double click of the mouse button for forward or strafe
    /// uses. Chocolate Doom: `dclick_use`.
    pub double_click_use: bool,
    /// Whether moving the mouse forward looks down instead of up.
    pub invert_mouse: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_run: false,
            always_allow_fists: false,
            screen_melt: true,
            show_messages: true,
            mouse_sensitivity: 5,
            mouselook: true,
            lookstrafe: false,
            double_click_use: false,
            invert_mouse: false,
        }
    }
}

impl Settings {
    /// How much the mouse sensitivity scales mouse motion: 1 at the default
    /// of 5, as the original's `(sensitivity + 5) / 10`. Source:
    /// `G_Responder`.
    fn mouse_scale(&self) -> f32 {
        (f32::from(self.mouse_sensitivity) + 5.0) / 10.0
    }

    /// Scales relative mouse motion for the view. Inverting the mouse only
    /// flips the vertical motion.
    pub(crate) fn look_delta(&self, x: f32, y: f32) -> [f32; 2] {
        let scale = self.mouse_scale();
        let vertical = if self.invert_mouse { -scale } else { scale };
        [x * scale, y * vertical]
    }

    pub(crate) fn change_mouse_sensitivity(&mut self, faster: bool) {
        self.mouse_sensitivity = if faster {
            (self.mouse_sensitivity + 1).min(9)
        } else {
            self.mouse_sensitivity.saturating_sub(1)
        };
    }
}

/// A text over the view that the player can switch on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextOption {
    Fps,
    MapTitle,
    MapStats,
    Speed,
    LastCommands,
}

/// Which of the [`TextOption`]s show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShownText {
    pub fps: bool,
    /// The map's title, on the automap.
    pub map_title: bool,
    /// The level's time, monsters, items and secrets, on the automap.
    pub map_stats: bool,
    /// How fast the player is, in status bars of WADs that can show it.
    pub speed: bool,
    /// What the player pressed last, in status bars of WADs that can show it.
    pub last_commands: bool,
}

impl Default for ShownText {
    fn default() -> Self {
        Self {
            fps: true,
            map_title: true,
            map_stats: false,
            speed: false,
            last_commands: false,
        }
    }
}

impl ShownText {
    pub(crate) const fn shows(self, option: TextOption) -> bool {
        match option {
            TextOption::Fps => self.fps,
            TextOption::MapTitle => self.map_title,
            TextOption::MapStats => self.map_stats,
            TextOption::Speed => self.speed,
            TextOption::LastCommands => self.last_commands,
        }
    }

    pub(crate) const fn toggle(&mut self, option: TextOption) {
        let shown = match option {
            TextOption::Fps => &mut self.fps,
            TextOption::MapTitle => &mut self.map_title,
            TextOption::MapStats => &mut self.map_stats,
            TextOption::Speed => &mut self.speed,
            TextOption::LastCommands => &mut self.last_commands,
        };
        *shown = !*shown;
    }
}

/// A developer switch under Options > Dev Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(feature = "devtools"),
    expect(dead_code, reason = "Dev Settings needs the devtools feature")
)]
pub(crate) enum DevOption {
    /// Lasts until the next level and is never saved.
    FreeFlight,
    /// Lasts until the next level and is never saved.
    Freeze,
    ShowPosition,
    HideWeapon,
    DoubleEscapeQuits,
    RendererInfo,
    ShowWorldTics,
}

/// The developer switches the configuration file keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DevSettings {
    /// Whether the player's position shows, as it always does in free
    /// flight.
    pub show_position: bool,
    pub hide_weapon: bool,
    pub double_escape_quits: bool,
    /// Whether the graphics backend, clusters and draw calls show.
    pub renderer_info: bool,
    pub show_world_tics: bool,
}

impl DevSettings {
    /// The switches in force: all off in a build without developer tools,
    /// which has no menu to turn them off again.
    pub(crate) const fn active(self) -> Self {
        if cfg!(feature = "devtools") {
            self
        } else {
            Self {
                show_position: false,
                hide_weapon: false,
                double_escape_quits: false,
                renderer_info: false,
                show_world_tics: false,
            }
        }
    }
}

/// Redlink-owned presentation preferences, separate from classic game settings.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RedlinkSettings {
    /// Master output volume, from 0 to 100 percent.
    pub master_volume: u8,
    /// Music bus volume, from 0 to 100 percent.
    pub music_volume: u8,
    /// Sound effects bus volume, from 0 to 100 percent.
    pub effects_volume: u8,
    /// Horizontal field of view of a 4:3 view, in degrees.
    pub field_of_view_degrees: f32,
    pub window_size: WindowSize,
    pub bindings: Bindings,
    /// Whether frames wait for the display's refresh.
    pub vsync: bool,
    /// Whether the sky is stretched to the height of the view.
    pub stretch_sky: bool,
    /// Whether skies taller than 128 rows are placed as in Helion's Dynamic
    /// sky mode.
    pub dynamic_sky: bool,
    pub shown_text: ShownText,
    pub accessibility: Accessibility,
    pub dev: DevSettings,
    pub player_name: String,
    /// How many quicksaves F6 keeps before it replaces the oldest.
    pub quicksave_slots: u8,
    /// Whether F6 and F9 ask before they save and load.
    pub confirm_quicksave: bool,
}

impl Default for RedlinkSettings {
    fn default() -> Self {
        Self {
            master_volume: 100,
            music_volume: 100,
            effects_volume: 100,
            field_of_view_degrees:
                redlink_render::DEFAULT_FIELD_OF_VIEW_DEGREES,
            window_size: WindowSize::default(),
            bindings: Bindings::default(),
            vsync: true,
            stretch_sky: false,
            dynamic_sky: false,
            shown_text: ShownText::default(),
            accessibility: Accessibility::default(),
            dev: DevSettings::default(),
            player_name: "Player".to_owned(),
            quicksave_slots: 5,
            confirm_quicksave: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Volume {
    Master,
    Music,
    Effects,
}

impl RedlinkSettings {
    pub(crate) fn volume_mut(&mut self, volume: Volume) -> &mut u8 {
        match volume {
            Volume::Master => &mut self.master_volume,
            Volume::Music => &mut self.music_volume,
            Volume::Effects => &mut self.effects_volume,
        }
    }

    pub(crate) fn change_field_of_view(&mut self, wider: bool) {
        let current = FIELD_OF_VIEW_STEPS
            .iter()
            .position(|&step| step == self.field_of_view_degrees)
            .unwrap_or(1);
        let next = if wider {
            (current + 1) % FIELD_OF_VIEW_STEPS.len()
        } else {
            (current + FIELD_OF_VIEW_STEPS.len() - 1)
                % FIELD_OF_VIEW_STEPS.len()
        };
        if let Some(step) = FIELD_OF_VIEW_STEPS.get(next) {
            self.field_of_view_degrees = *step;
        }
    }
}

/// The longest player name, which fits its menu row in the widest letters.
pub(crate) const PLAYER_NAME_LENGTH: usize = 20;

/// `text` as a player name, cut to [`PLAYER_NAME_LENGTH`] characters; none
/// when it is blank.
pub(crate) fn player_name(text: &str) -> Option<String> {
    let name: String = text
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(PLAYER_NAME_LENGTH)
        .collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redlink_field_of_view_cycles_through_its_steps_and_wraps() {
        let mut settings = RedlinkSettings::default();
        assert_eq!(settings.field_of_view_degrees, 90.0);
        settings.change_field_of_view(true);
        assert_eq!(settings.field_of_view_degrees, 100.0);
        settings.change_field_of_view(true);
        settings.change_field_of_view(true);
        assert_eq!(settings.field_of_view_degrees, 120.0);
        settings.change_field_of_view(true);
        assert_eq!(settings.field_of_view_degrees, 75.0);
        settings.change_field_of_view(false);
        assert_eq!(settings.field_of_view_degrees, 120.0);
    }
}
