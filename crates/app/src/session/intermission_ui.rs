use redlink_definitions::MapNamingScheme;
use redlink_resources::LumpName;

use super::Session;
use crate::map_progression;
use crate::screen::ScreenPicture;
use crate::ui::{ScreenUi, ScreenUiBuilder};

impl Session {
    pub(super) fn build_stats_ui(
        &self,
        map: LumpName,
        tics: u32,
        [kills_percent, items_percent, secrets_percent]: [Option<u32>; 3],
        backdrop: Option<ScreenPicture>,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font.clone());
        if let Some(backdrop) = backdrop {
            builder.picture(backdrop, [0.0, 0.0]);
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
        for (name, label, y, percent) in [
            ("WIOSTK", "KILLS", 50.0, kills_percent),
            ("WIOSTI", "ITEMS", 75.0, items_percent),
            ("WISCRT2", "SECRETS", 100.0, secrets_percent),
        ] {
            let label_picture = self.picture(name);
            if let Some(picture) = label_picture {
                builder.picture(picture, [50.0, y]);
            } else {
                builder.text(label, [50.0, y]);
            }
            if let Some(percent) = percent {
                self.add_wad_percentage(&mut builder, percent, 270.0, y);
            } else {
                builder.right_aligned_text("N/A", [270.0, y + 4.0]);
            }
        }
        self.add_centered_time(&mut builder, tics / 35);
        Some(builder.build())
    }

    fn add_wad_percentage(
        &self,
        builder: &mut ScreenUiBuilder,
        value: u32,
        right: f32,
        y: f32,
    ) {
        let value = value.min(100);
        let digits = if value >= 10 {
            vec![value / 10, value % 10]
        } else {
            vec![value]
        };
        let mut pieces: Vec<_> = digits
            .into_iter()
            .filter_map(|digit| self.picture(&format!("WINUM{digit}")))
            .collect();
        let percent = self.picture("WIPCNT");
        if let Some(percent) = percent {
            pieces.push(percent);
        }
        let total_width =
            pieces.iter().map(|piece| f32::from(piece.width)).sum::<f32>()
                + (pieces.len().saturating_sub(1) as f32 * 2.0);
        let mut x = right - total_width;
        for piece in pieces {
            builder.picture(piece, [x, y]);
            x += f32::from(piece.width) + 2.0;
        }
    }

    pub(super) fn build_next_location_ui(
        &self,
        destination: Option<LumpName>,
        backdrop: Option<ScreenPicture>,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font);
        if let Some(backdrop) = backdrop {
            builder.picture(backdrop, [0.0, 0.0]);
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

    fn add_centered_time(&self, builder: &mut ScreenUiBuilder, seconds: u32) {
        let mut pieces = Vec::new();
        if let Some(time) = self.picture("WITIME") {
            pieces.push(time);
        }
        if seconds > 61 * 59 {
            if let Some(sucks) = self.picture("WISUCKS") {
                pieces.push(sucks);
            }
        } else {
            let minutes = seconds / 60;
            let remainder = seconds % 60;
            let digits = [
                minutes / 10,
                minutes % 10,
                10,
                remainder / 10,
                remainder % 10,
            ];
            for digit in digits {
                let lump = if digit == 10 {
                    "WICOLON".to_owned()
                } else {
                    format!("WINUM{digit}")
                };
                if let Some(picture) = self.picture(&lump) {
                    pieces.push(picture);
                }
            }
        }
        let total_width =
            pieces.iter().map(|piece| f32::from(piece.width)).sum::<f32>()
                + (pieces.len().saturating_sub(1) as f32 * 2.0);
        let mut x = (320.0 - total_width) * 0.5;
        for piece in pieces {
            builder.picture(piece, [x, 168.0]);
            x += f32::from(piece.width) + 2.0;
        }
    }

    pub(super) fn picture(&self, name: &str) -> Option<ScreenPicture> {
        let name = LumpName::parse(name).ok()?;
        self.screen_pictures.as_ref()?.get(name)
    }
}
