//! The configuration file: one `name value` pair a line, as the original's
//! `default.cfg`. Names follow the original where it has the setting,
//! Boom-family ports for their options, and carry a `redlink_` or `compat_`
//! prefix for Redlink's own. Text values are quoted.

use std::io;
use std::path::{Path, PathBuf};

use redlink_definitions::CompatibilityFlags;
use redlink_render::ColorBlindFilter;
use tracing::warn;

use crate::accessibility::MAX_EXTRA_LIGHT;
use crate::saved_game::MAX_QUICKSAVE_SLOTS;
use crate::settings::{RedlinkSettings, Settings, WindowSize, player_name};

const FILE_NAME: &str = "redlink.cfg";

/// Everything the configuration file keeps.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Config {
    pub(crate) settings: Settings,
    pub(crate) redlink: RedlinkSettings,
    /// The view size. Source: `screenblocks`.
    pub(crate) screen_blocks: u8,
    /// The gamma correction level. Source: `usegamma`.
    pub(crate) gamma: u8,
    pub(crate) compatibility: CompatibilityFlags,
    pub(crate) ghost_monsters: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            redlink: RedlinkSettings::default(),
            screen_blocks: 10,
            gamma: 0,
            compatibility: CompatibilityFlags::DEFAULT,
            ghost_monsters: true,
        }
    }
}

type FlagField = fn(&mut CompatibilityFlags) -> &mut bool;

/// Every compatibility flag by its file name.
const COMPATIBILITY_FLAGS: [(&str, FlagField); 15] = [
    ("compat_hitscan_thing_diagonal", |f| &mut f.hitscan_thing_diagonal),
    ("compat_blockmap_hitscan_miss", |f| &mut f.blockmap_hitscan_miss),
    ("compat_blocklink_misses", |f| &mut f.blocklink_misses),
    ("compat_infinitely_tall_things", |f| &mut f.infinitely_tall_things),
    ("compat_classic_wall_sliding", |f| &mut f.classic_wall_sliding),
    ("compat_sky_unaffected_by_invulnerability", |f| {
        &mut f.sky_unaffected_by_invulnerability
    }),
    ("compat_nightmare_refuses_cheats", |f| &mut f.nightmare_refuses_cheats),
    ("compat_positive_moves_split_only", |f| &mut f.positive_moves_split_only),
    ("compat_monsters_telefrag_on_map30", |f| {
        &mut f.monsters_telefrag_on_map30
    }),
    ("compat_slide_traces_whole_lines", |f| &mut f.slide_traces_whole_lines),
    ("compat_corpses_slide_off_steps", |f| &mut f.corpses_slide_off_steps),
    ("compat_shots_pass_through_planes", |f| &mut f.shots_pass_through_planes),
    ("compat_hall_of_mirrors", |f| &mut f.hall_of_mirrors),
    ("compat_lost_soul_limit", |f| &mut f.lost_soul_limit),
    ("compat_sounds_cut_on_removal", |f| &mut f.sounds_cut_on_removal),
];

impl Config {
    /// Reads `text` over the defaults. Lines starting with `#` are comments.
    /// Unknown names and unreadable values are skipped, so a file from
    /// another version still loads.
    pub(crate) fn parse(text: &str) -> Self {
        let mut config = Self::default();
        for line in text.lines() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            let Some((name, value)) =
                line.trim().split_once(char::is_whitespace)
            else {
                continue;
            };
            let value = value.trim();
            if !config.set(name, value) {
                warn!(name, value, "skipping a configuration line");
            }
        }
        config
    }

    /// Sets the setting `name` to `value`, returning whether both are known.
    fn set(&mut self, name: &str, value: &str) -> bool {
        let flag = || match value {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        };
        let set_flag = |field: &mut bool| flag().map(|value| *field = value);
        let number = |range: std::ops::RangeInclusive<u8>| {
            value.parse().ok().filter(|number| range.contains(number))
        };
        let accessibility = &mut self.redlink.accessibility;
        let set = match name {
            "redlink_master_volume" => {
                number(0..=100).map(|value| self.redlink.master_volume = value)
            }
            "redlink_music_volume" => {
                number(0..=100).map(|value| self.redlink.music_volume = value)
            }
            "redlink_effects_volume" => {
                number(0..=100).map(|value| self.redlink.effects_volume = value)
            }
            "mouse_sensitivity" => number(0..=9)
                .map(|value| self.settings.mouse_sensitivity = value),
            "lookstrafe" => set_flag(&mut self.settings.lookstrafe),
            "dclick_use" => set_flag(&mut self.settings.double_click_use),
            "mouselook" => set_flag(&mut self.settings.mouselook),
            "invertmouse" => set_flag(&mut self.settings.invert_mouse),
            "show_messages" => set_flag(&mut self.settings.show_messages),
            "screenblocks" => {
                number(2..=99).map(|value| self.screen_blocks = value)
            }
            "usegamma" => number(0..=4).map(|value| self.gamma = value),
            "redlink_always_allow_fists" => {
                set_flag(&mut self.settings.always_allow_fists)
            }
            "autorun" => set_flag(&mut self.settings.always_run),
            "stretchsky" => set_flag(&mut self.redlink.stretch_sky),
            "redlink_dynamic_sky" => set_flag(&mut self.redlink.dynamic_sky),
            "redlink_screen_melt" => set_flag(&mut self.settings.screen_melt),
            "redlink_vsync" => set_flag(&mut self.redlink.vsync),
            "redlink_field_of_view" => value
                .parse::<f32>()
                .ok()
                .filter(|degrees| degrees.is_finite())
                .map(|degrees| self.redlink.field_of_view_degrees = degrees),
            "redlink_window_size" => WindowSize::from_config(value)
                .map(|size| self.redlink.window_size = size),
            "redlink_show_fps" => set_flag(&mut self.redlink.shown_text.fps),
            "redlink_show_map_title" => {
                set_flag(&mut self.redlink.shown_text.map_title)
            }
            "redlink_show_map_stats" => {
                set_flag(&mut self.redlink.shown_text.map_stats)
            }
            "redlink_show_speed" => {
                set_flag(&mut self.redlink.shown_text.speed)
            }
            "redlink_show_last_commands" => {
                set_flag(&mut self.redlink.shown_text.last_commands)
            }
            "redlink_view_bob" => {
                number(0..=100).map(|percent| accessibility.view_bob = percent)
            }
            "redlink_weapon_bob" => number(0..=100)
                .map(|percent| accessibility.weapon_bob = percent),
            "redlink_damage_tint" => number(0..=100)
                .map(|percent| accessibility.damage_tint = percent),
            "redlink_pickup_tint" => number(0..=100)
                .map(|percent| accessibility.pickup_tint = percent),
            "redlink_flickering_lights" => {
                set_flag(&mut accessibility.flickering_lights)
            }
            "redlink_weapon_flash_lighting" => {
                set_flag(&mut accessibility.weapon_flash_lighting)
            }
            "redlink_weapon_flash_sprite" => {
                set_flag(&mut accessibility.weapon_flash_sprite)
            }
            "redlink_extra_light" => number(0..=MAX_EXTRA_LIGHT)
                .map(|steps| accessibility.extra_light = steps),
            "redlink_invulnerability_colors" => {
                set_flag(&mut accessibility.invulnerability_colors)
            }
            "redlink_color_blind_filter" => value
                .parse::<usize>()
                .ok()
                .and_then(|index| ColorBlindFilter::ALL.get(index))
                .map(|filter| accessibility.color_blind_filter = *filter),
            "redlink_dev_show_position" => {
                set_flag(&mut self.redlink.dev.show_position)
            }
            "redlink_dev_hide_weapon" => {
                set_flag(&mut self.redlink.dev.hide_weapon)
            }
            "redlink_dev_double_escape_quits" => {
                set_flag(&mut self.redlink.dev.double_escape_quits)
            }
            "redlink_dev_renderer_info" => {
                set_flag(&mut self.redlink.dev.renderer_info)
            }
            "redlink_dev_show_world_tics" => {
                set_flag(&mut self.redlink.dev.show_world_tics)
            }
            "redlink_quicksave_slots" => number(1..=MAX_QUICKSAVE_SLOTS)
                .map(|slots| self.redlink.quicksave_slots = slots),
            "redlink_confirm_quicksave" => {
                set_flag(&mut self.redlink.confirm_quicksave)
            }
            "redlink_player_name" => value
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'))
                .and_then(player_name)
                .map(|name| self.redlink.player_name = name),
            "compat_ghost_monsters" => set_flag(&mut self.ghost_monsters),
            _ => self
                .redlink
                .bindings
                .set_config_value(name, value)
                .and_then(|valid| valid.then_some(()))
                .or_else(|| {
                    COMPATIBILITY_FLAGS
                        .iter()
                        .find(|(flag_name, _)| *flag_name == name)
                        .and_then(|(_, field)| {
                            set_flag(field(&mut self.compatibility))
                        })
                }),
        };
        set.is_some()
    }

    /// The settings that differ from `before`, each with its name, the value
    /// before and the value now.
    pub(crate) fn changes(&self, before: &Self) -> Vec<[String; 3]> {
        let pair = |line: &str| {
            let (name, value) = line.split_once(' ').unwrap_or((line, ""));
            (name.to_owned(), value.to_owned())
        };
        let (before, now) = (before.text(), self.text());
        before
            .lines()
            .zip(now.lines())
            .filter(|(before, now)| before != now)
            .map(|(before, now)| {
                let (name, now) = pair(now);
                [name, pair(before).1, now]
            })
            .collect()
    }

    /// The file's text, one setting a line.
    pub(crate) fn text(&self) -> String {
        let flag = |value: bool| u8::from(value).to_string();
        let accessibility = &self.redlink.accessibility;
        let mut lines = vec![
            ("redlink_master_volume", self.redlink.master_volume.to_string()),
            ("redlink_music_volume", self.redlink.music_volume.to_string()),
            ("redlink_effects_volume", self.redlink.effects_volume.to_string()),
            ("mouse_sensitivity", self.settings.mouse_sensitivity.to_string()),
            ("mouselook", flag(self.settings.mouselook)),
            ("lookstrafe", flag(self.settings.lookstrafe)),
            ("dclick_use", flag(self.settings.double_click_use)),
            ("invertmouse", flag(self.settings.invert_mouse)),
            ("show_messages", flag(self.settings.show_messages)),
            ("screenblocks", self.screen_blocks.to_string()),
            ("usegamma", self.gamma.to_string()),
            (
                "redlink_always_allow_fists",
                flag(self.settings.always_allow_fists),
            ),
            ("autorun", flag(self.settings.always_run)),
            ("stretchsky", flag(self.redlink.stretch_sky)),
            ("redlink_dynamic_sky", flag(self.redlink.dynamic_sky)),
            ("redlink_screen_melt", flag(self.settings.screen_melt)),
            ("redlink_vsync", flag(self.redlink.vsync)),
            (
                "redlink_field_of_view",
                self.redlink.field_of_view_degrees.to_string(),
            ),
            ("redlink_window_size", self.redlink.window_size.config_value()),
            ("redlink_show_fps", flag(self.redlink.shown_text.fps)),
            ("redlink_show_map_title", flag(self.redlink.shown_text.map_title)),
            ("redlink_show_map_stats", flag(self.redlink.shown_text.map_stats)),
            ("redlink_show_speed", flag(self.redlink.shown_text.speed)),
            (
                "redlink_show_last_commands",
                flag(self.redlink.shown_text.last_commands),
            ),
            ("redlink_view_bob", accessibility.view_bob.to_string()),
            ("redlink_weapon_bob", accessibility.weapon_bob.to_string()),
            ("redlink_damage_tint", accessibility.damage_tint.to_string()),
            ("redlink_pickup_tint", accessibility.pickup_tint.to_string()),
            (
                "redlink_flickering_lights",
                flag(accessibility.flickering_lights),
            ),
            (
                "redlink_weapon_flash_lighting",
                flag(accessibility.weapon_flash_lighting),
            ),
            (
                "redlink_weapon_flash_sprite",
                flag(accessibility.weapon_flash_sprite),
            ),
            ("redlink_extra_light", accessibility.extra_light.to_string()),
            (
                "redlink_invulnerability_colors",
                flag(accessibility.invulnerability_colors),
            ),
            (
                "redlink_color_blind_filter",
                (accessibility.color_blind_filter as u8).to_string(),
            ),
            (
                "redlink_quicksave_slots",
                self.redlink.quicksave_slots.to_string(),
            ),
            ("redlink_confirm_quicksave", flag(self.redlink.confirm_quicksave)),
            (
                "redlink_player_name",
                format!("\"{}\"", self.redlink.player_name),
            ),
            ("redlink_dev_show_position", flag(self.redlink.dev.show_position)),
            ("redlink_dev_hide_weapon", flag(self.redlink.dev.hide_weapon)),
            (
                "redlink_dev_double_escape_quits",
                flag(self.redlink.dev.double_escape_quits),
            ),
            ("redlink_dev_renderer_info", flag(self.redlink.dev.renderer_info)),
            (
                "redlink_dev_show_world_tics",
                flag(self.redlink.dev.show_world_tics),
            ),
            ("compat_ghost_monsters", flag(self.ghost_monsters)),
        ];
        let mut compatibility = self.compatibility;
        for (name, field) in COMPATIBILITY_FLAGS {
            lines.push((name, flag(*field(&mut compatibility))));
        }
        let mut text: String = lines
            .into_iter()
            .map(|(name, value)| format!("{name} {value}\n"))
            .collect();
        text.push_str(&self.redlink.bindings.config_text());
        text
    }
}

/// Where the configuration is loaded from and saved to.
#[derive(Clone, Debug)]
pub(crate) struct ConfigFile {
    path: PathBuf,
}

impl ConfigFile {
    /// `path` when given, else `redlink.cfg` in the platform's
    /// configuration folder, if one is known.
    pub(crate) fn locate(path: Option<PathBuf>) -> Option<Self> {
        path.or_else(|| Some(config_folder()?.join(FILE_NAME)))
            .map(|path| Self { path })
    }

    /// The saved configuration, or the defaults when there is none.
    pub(crate) fn load(&self) -> Config {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => Config::parse(&text),
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    warn!(path = %self.path.display(), %error, "could not read the configuration");
                }
                Config::default()
            }
        }
    }

    /// Writes `config`, replacing the file whole.
    pub(crate) fn save(&self, config: &Config) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let partial = self.path.with_extension("cfg.partial");
        std::fs::write(&partial, config.text())?;
        std::fs::rename(&partial, &self.path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

fn config_folder() -> Option<PathBuf> {
    let variable = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let base = if cfg!(windows) {
        variable("APPDATA")
    } else if cfg!(target_os = "macos") {
        variable("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        variable("XDG_CONFIG_HOME")
            .or_else(|| variable("HOME").map(|home| home.join(".config")))
    };
    base.map(|base| base.join("redlink"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::Accessibility;
    use crate::settings::DevSettings;

    #[test]
    fn a_saved_configuration_reads_back_the_same() {
        let mut config = Config::default();
        config.settings.mouse_sensitivity = 8;
        config.settings.mouselook = false;
        config.settings.lookstrafe = true;
        config.settings.double_click_use = true;
        config.settings.invert_mouse = true;
        config.settings.always_run = true;
        config.settings.always_allow_fists = true;
        config.settings.screen_melt = false;
        config.redlink.vsync = false;
        config.redlink.stretch_sky = true;
        config.redlink.dynamic_sky = true;
        config.redlink.field_of_view_degrees = 110.0;
        config.redlink.shown_text.fps = false;
        config.redlink.shown_text.map_title = false;
        config.redlink.shown_text.map_stats = true;
        config.redlink.shown_text.speed = true;
        config.redlink.shown_text.last_commands = true;
        config.redlink.accessibility = Accessibility {
            view_bob: 0,
            weapon_bob: 10,
            damage_tint: 20,
            pickup_tint: 30,
            flickering_lights: false,
            weapon_flash_lighting: false,
            weapon_flash_sprite: false,
            extra_light: 4,
            invulnerability_colors: false,
            color_blind_filter: ColorBlindFilter::Tritanopia,
        };
        config.redlink.dev = DevSettings {
            show_position: true,
            hide_weapon: true,
            double_escape_quits: true,
            renderer_info: true,
            show_world_tics: true,
        };
        config.redlink.player_name = "Doom \"guy\" # 1".to_owned();
        config.redlink.quicksave_slots = 12;
        config.redlink.confirm_quicksave = false;
        config.screen_blocks = 7;
        config.gamma = 3;
        config.ghost_monsters = false;
        config.compatibility.blocklink_misses = true;
        config.compatibility.corpses_slide_off_steps = false;
        assert_eq!(Config::parse(&config.text()).text(), config.text());
    }

    #[test]
    fn every_compatibility_flag_is_saved() {
        let flags = |value| {
            let mut flags = CompatibilityFlags::DEFAULT;
            for (_, field) in COMPATIBILITY_FLAGS {
                *field(&mut flags) = value;
            }
            flags
        };
        for value in [false, true] {
            let config =
                Config { compatibility: flags(value), ..Config::default() };
            assert_eq!(Config::parse(&config.text()).text(), config.text());
        }
        // Listing every field fails to build when a flag is added, until
        // it is added to the file too.
        assert_eq!(
            flags(true),
            CompatibilityFlags {
                hitscan_thing_diagonal: true,
                blockmap_hitscan_miss: true,
                blocklink_misses: true,
                infinitely_tall_things: true,
                classic_wall_sliding: true,
                sky_unaffected_by_invulnerability: true,
                nightmare_refuses_cheats: true,
                positive_moves_split_only: true,
                monsters_telefrag_on_map30: true,
                slide_traces_whole_lines: true,
                corpses_slide_off_steps: true,
                shots_pass_through_planes: true,
                hall_of_mirrors: true,
                lost_soul_limit: true,
                sounds_cut_on_removal: true,
            }
        );
    }

    #[test]
    fn the_example_file_lists_every_setting_at_its_default() {
        let example = include_str!("../../../docs/redlink.cfg.example");
        let settings: Vec<&str> = example
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect();
        let mut config = Config::default();
        for line in &settings {
            let (name, value) = line.split_once(' ').unwrap();
            assert!(config.set(name, value), "{line}");
        }
        assert_eq!(config.text(), Config::default().text());
        assert_eq!(settings.len(), Config::default().text().lines().count());
    }

    #[test]
    fn changes_name_each_setting_with_both_values() {
        let before = Config::default();
        let mut now = before.clone();
        assert!(now.changes(&before).is_empty());

        now.settings.show_messages = false;
        now.redlink.master_volume = 40;
        now.redlink.player_name = "two words".to_owned();
        let volume = before.redlink.master_volume.to_string();
        let name = format!("\"{}\"", before.redlink.player_name);

        assert_eq!(
            now.changes(&before),
            [
                ["redlink_master_volume", &volume, "40"],
                ["show_messages", "1", "0"],
                ["redlink_player_name", &name, "\"two words\""],
            ]
        );
    }

    #[test]
    fn unknown_names_and_bad_values_keep_the_defaults() {
        let config = Config::parse(
            "mouse_sensitivity 12\nscreenblocks x\nfuture_option 1\n\
             autorun 1 extra\nredlink_player_name \" \"\n\
             show_messages 0\n",
        );
        assert_eq!(
            config,
            Config {
                settings: Settings {
                    show_messages: false,
                    ..Settings::default()
                },
                ..Config::default()
            }
        );
    }
}
