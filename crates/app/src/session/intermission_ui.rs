use redlink_definitions::MapNamingScheme;
use redlink_resources::LumpName;

use super::Session;
use super::intermission_map::IntermissionMap;
use super::intermission_stats::StatsCount;
use crate::map_progression;
use crate::screen::ScreenPicture;
use crate::ui::{ScreenUi, ScreenUiBuilder};

/// Where the tallies and times sit. Source: `SP_STATSX`, `SP_STATSY`,
/// `SP_TIMEX`, `SP_TIMEY`.
const STATS_LEFT: f32 = 50.0;
const STATS_TOP: f32 = 50.0;
const TIME_LEFT: f32 = 16.0;
const TIME_TOP: f32 = 168.0;

impl Session {
    pub(super) fn build_stats_ui(
        &self,
        map: LumpName,
        stats: &StatsCount,
        backdrop: Option<ScreenPicture>,
        episode_map: Option<&IntermissionMap>,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font.clone());
        if let Some(backdrop) = backdrop {
            builder.picture(backdrop, [0.0, 0.0]);
        }
        if let Some(map) = episode_map {
            map.append_animations(&|name| self.picture(name), &mut builder);
        }
        let title = map_progression::map_title_picture(map)
            .and_then(|name| self.screen_pictures.as_ref()?.get(name));
        let finish = self.picture("WIF");
        let title_bottom = if let Some(title) = title {
            builder.picture(title, [160.0 - f32::from(title.width) * 0.5, 2.0]);
            2.0 + f32::from(title.height) * 1.25
        } else {
            let title = self
                .resources
                .as_ref()
                .and_then(|resources| resources.map_title(map.as_str()))
                .unwrap_or_else(|| map.as_str().to_owned());
            builder.centered_text(&title.to_uppercase(), [160.0, 2.0]);
            18.0
        };
        if let Some(finish) = finish {
            builder.picture(
                finish,
                [160.0 - f32::from(finish.width) * 0.5, title_bottom],
            );
        }
        let line_height = self
            .picture("WINUM0")
            .map_or(18.0, |digit| f32::from(digit.height * 3 / 2));
        for (index, (name, label)) in
            [("WIOSTK", "KILLS"), ("WIOSTI", "ITEMS"), ("WISCRT2", "SECRET")]
                .into_iter()
                .enumerate()
        {
            let y = STATS_TOP + index as f32 * line_height;
            if let Some(picture) = self.picture(name) {
                builder.picture(picture, [STATS_LEFT, y]);
            } else {
                builder.text(label, [STATS_LEFT, y]);
            }
            if let Some(percent) = stats.percent(index) {
                self.add_percent(&mut builder, 320.0 - STATS_LEFT, y, percent);
            }
        }
        self.add_label(&mut builder, "WITIME", "TIME", [TIME_LEFT, TIME_TOP]);
        if let Some(seconds) = stats.seconds() {
            self.add_time(&mut builder, 160.0 - TIME_LEFT, seconds);
        }
        if let Some(par) = stats.par_seconds() {
            self.add_label(
                &mut builder,
                "WIPAR",
                "PAR",
                [160.0 + TIME_LEFT, TIME_TOP],
            );
            if let Some(par) = par {
                self.add_time(&mut builder, 320.0 - TIME_LEFT, par);
            }
        }
        Some(builder.build())
    }

    fn add_label(
        &self,
        builder: &mut ScreenUiBuilder,
        name: &str,
        fallback: &str,
        origin: [f32; 2],
    ) {
        if let Some(picture) = self.picture(name) {
            builder.picture(picture, origin);
        } else {
            builder.text(fallback, origin);
        }
    }

    /// Draws `value`'s digits right to left, ending at `right`, `digits`
    /// wide or as wide as the number, and returns the left edge. Source:
    /// `WI_drawNum`.
    fn add_number(
        &self,
        builder: &mut ScreenUiBuilder,
        right: f32,
        y: f32,
        mut value: u32,
        digits: Option<u32>,
    ) -> f32 {
        let Some(width) =
            self.picture("WINUM0").map(|digit| f32::from(digit.width))
        else {
            return right;
        };
        let digits = digits.unwrap_or_else(|| value.max(1).ilog10() + 1);
        let mut x = right;
        for _ in 0..digits {
            x -= width;
            if let Some(digit) = self.picture(&format!("WINUM{}", value % 10)) {
                builder.picture(digit, [x, y]);
            }
            value /= 10;
        }
        x
    }

    /// The number ends where the percent sign starts. Source:
    /// `WI_drawPercent`.
    fn add_percent(
        &self,
        builder: &mut ScreenUiBuilder,
        x: f32,
        y: f32,
        percent: u32,
    ) {
        if let Some(sign) = self.picture("WIPCNT") {
            builder.picture(sign, [x, y]);
        }
        self.add_number(builder, x, y, percent, None);
    }

    pub(super) fn build_next_location_ui(
        &self,
        destination: Option<LumpName>,
        backdrop: Option<ScreenPicture>,
        episode_map: Option<&IntermissionMap>,
        pointer_on: bool,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font);
        if let Some(backdrop) = backdrop {
            builder.picture(backdrop, [0.0, 0.0]);
        }
        if let Some(map) = episode_map {
            let picture = |name: &str| self.picture(name);
            map.append_animations(&picture, &mut builder);
            map.append_locations(&picture, pointer_on, &mut builder);
        }
        if let Some(entering) = self.picture("WIENTER") {
            builder.picture(
                entering,
                [160.0 - f32::from(entering.width) * 0.5, 2.0],
            );
        }
        if let Some(destination) = destination {
            if let Some(title) = map_progression::map_title_picture(destination)
                .and_then(|name| self.screen_pictures.as_ref()?.get(name))
            {
                builder.picture(
                    title,
                    [160.0 - f32::from(title.width) * 0.5, 34.0],
                );
            } else {
                let title = self
                    .resources
                    .as_ref()
                    .and_then(|resources| {
                        resources.map_title(destination.as_str())
                    })
                    .unwrap_or_else(|| destination.as_str().to_owned());
                builder.centered_text(&title.to_uppercase(), [160.0, 34.0]);
            }
        }
        Some(builder.build())
    }

    pub(super) fn build_finale_ui(
        &self,
        backdrop: Option<ScreenPicture>,
        endgame: bool,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font);
        if let Some(backdrop) = backdrop {
            builder.picture(backdrop, [0.0, 0.0]);
        }
        if endgame {
            builder.centered_text("THE END", [160.0, 12.0]);
        } else if self.map_naming_scheme == Some(MapNamingScheme::Numbered) {
            builder.centered_text("FINALE", [160.0, 12.0]);
        }
        Some(builder.build())
    }

    /// Draws `seconds` as two-digit fields separated by colons, ending at
    /// `right`; past 61:59 the original says it sucks. Source: `WI_drawTime`.
    fn add_time(
        &self,
        builder: &mut ScreenUiBuilder,
        right: f32,
        seconds: u32,
    ) {
        if seconds > 61 * 59 {
            if let Some(sucks) = self.picture("WISUCKS") {
                builder
                    .picture(sucks, [right - f32::from(sucks.width), TIME_TOP]);
            }
            return;
        }
        let colon = self.picture("WICOLON");
        let colon_width = colon.map_or(0.0, |colon| f32::from(colon.width));
        let mut x = right;
        let mut divisor = 1;
        loop {
            let field = seconds / divisor % 60;
            x = self.add_number(builder, x, TIME_TOP, field, Some(2))
                - colon_width;
            divisor *= 60;
            if (divisor == 60 || seconds / divisor > 0)
                && let Some(colon) = colon
            {
                builder.picture(colon, [x, TIME_TOP]);
            }
            if seconds / divisor == 0 {
                break;
            }
        }
    }

    pub(super) fn picture(&self, name: &str) -> Option<ScreenPicture> {
        let name = LumpName::parse(name).ok()?;
        self.screen_pictures.as_ref()?.get(name)
    }
}
