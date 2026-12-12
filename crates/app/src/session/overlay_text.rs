//! Text over the view and the automap: the map's title at the bottom left, and
//! NOCLIP, the frame rate and the level's time and stats at the top right.

use redlink_engine::RuntimeLevel;

use super::intermission::item_totals;
use crate::screen::ScreenFont;
use crate::settings::ShownText;
use crate::ui::{ScreenUi, ScreenUiId};

const TICS_PER_SECOND: u32 = 35;

pub(super) struct OverlayText {
    line_height: f32,
    title: ScreenUiId,
    noclip: ScreenUiId,
    fps: ScreenUiId,
    /// The level's time, monsters, items and secrets.
    stats: [ScreenUiId; 4],
    /// The level tic the stats were last counted on.
    counted_tic: Option<u32>,
    shown: ShownText,
}

impl OverlayText {
    pub(super) fn new(text: &mut ScreenUi, font: &ScreenFont) -> Self {
        Self {
            line_height: f32::from(font.line_height()),
            title: text.add("", [0.0; 2]),
            noclip: text.add_right_aligned("NOCLIP", [0.0; 2]),
            fps: text.add_right_aligned("FPS: 0", [0.0; 2]),
            stats: std::array::from_fn(|_| {
                text.add_right_aligned("", [0.0; 2])
            }),
            counted_tic: None,
            shown: ShownText::default(),
        }
    }

    pub(super) fn set_title(&self, text: &mut ScreenUi, title: &str) {
        text.set_text(self.title, title);
    }

    pub(super) fn set_fps(&self, text: &mut ScreenUi, fps: u32) {
        text.set_text(self.fps, &format!("FPS: {fps}"));
    }

    pub(super) const fn show(&mut self, shown: ShownText) {
        self.shown = shown;
    }

    /// Counts the stats of `level`, at most once a tic while they show.
    pub(super) fn count(
        &mut self,
        text: &mut ScreenUi,
        level: &RuntimeLevel,
        tic: u32,
    ) {
        if self.shown.map_stats && self.counted_tic != Some(tic) {
            self.counted_tic = Some(tic);
            let totals = [
                level.kill_totals(),
                item_totals(level),
                level.secret_totals(),
            ];
            self.set_stats(text, tic, totals);
        }
    }

    fn set_stats(
        &self,
        text: &mut ScreenUi,
        tics: u32,
        [monsters, items, secrets]: [(u32, u32); 3],
    ) {
        let total = |label, (count, total)| format!("{label}: {count}/{total}");
        let lines = [
            clock(tics),
            total("Monsters", monsters),
            total("Items", items),
            total("Secrets", secrets),
        ];
        for (id, line) in self.stats.into_iter().zip(lines) {
            text.set_text(id, &line);
        }
    }

    /// Places the title above `hud_top`, and stacks the other lines that show
    /// down from the `top_right` corner.
    pub(super) fn place(
        &self,
        text: &mut ScreenUi,
        map_open: bool,
        noclip: bool,
        top_right: [f32; 2],
        hud_top: f32,
    ) {
        let title_top = hud_top - 1.0 - self.line_height;
        text.set_position(self.title, [0.0, title_top]);
        text.set_visible(self.title, map_open && self.shown.map_title);
        let stats = map_open && self.shown.map_stats;
        let [right, mut y] = top_right;
        let lines = [(self.noclip, noclip), (self.fps, self.shown.fps)]
            .into_iter()
            .chain(self.stats.map(|id| (id, stats)));
        for (id, shown) in lines {
            text.set_position(id, [right, y]);
            text.set_visible(id, shown);
            if shown {
                y += self.line_height;
            }
        }
    }
}

/// `tics` as hours, minutes and seconds.
fn clock(tics: u32) -> String {
    let seconds = tics / TICS_PER_SECOND;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

#[cfg(test)]
mod tests;
