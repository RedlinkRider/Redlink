use redlink_render::{ScreenShade, ScreenSprite};

use crate::screen::ScreenPicture;
use crate::ui::{ScreenUi, ScreenUiId};

use super::{
    DoomMenu, DoomMenuPage, ITEM_STEP, MAIN_ITEM_X, QUIT_CYCLE,
    SKULL_FRAME_SECONDS, SKULL_Y_OFFSET,
};

impl DoomMenu {
    pub(super) fn append_sprites(
        &mut self,
        elapsed: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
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
            DoomMenuPage::NightmareConfirm
            | DoomMenuPage::EpisodeUnavailable
            | DoomMenuPage::QuitConfirm
            | DoomMenuPage::EndGameConfirm => {
                self.append_message(output);
                return;
            }
            DoomMenuPage::ReadThis => {
                self.append_help_page(output);
                return;
            }
            DoomMenuPage::Options => {
                self.append_options_sprites(output);
                return;
            }
            DoomMenuPage::Main => {}
        }
        let logo_drawn = append_picture(self.logo, [94.0, 2.0], output);
        let _ = self.fallback.set_visible(self.title_id, !logo_drawn);
        self.append_item_pictures(output);
        self.append_selection_cursor(
            MAIN_ITEM_X,
            self.main_top,
            self.selected,
            self.cursor_id,
            output,
        );
        self.fallback.append_sprites(output);
        let _ = self.fallback.set_visible(self.title_id, false);
        let _ = self.fallback.set_visible(self.cursor_id, false);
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

    fn append_message(&mut self, output: &mut Vec<ScreenSprite>) {
        self.hide_main_fallback();
        let label_ids = match self.page {
            DoomMenuPage::EpisodeUnavailable => &self.unavailable_label_ids,
            DoomMenuPage::EndGameConfirm => &self.end_game_label_ids,
            DoomMenuPage::QuitConfirm => self
                .quit_label_ids
                .get(self.quit_message)
                .map_or(&[][..], Vec::as_slice),
            _ => &self.confirm_label_ids,
        };
        append_visible_text(&mut self.fallback, label_ids, output);
    }

    pub(super) fn item_y(&self, row: usize) -> f32 {
        self.main_top + row as f32 * ITEM_STEP
    }

    fn append_help_page(&mut self, output: &mut Vec<ScreenSprite>) {
        self.hide_main_fallback();
        let Some(page) = self.help_pages.get(self.help_page).copied() else {
            return;
        };
        append_full_screen_picture(page.picture, self.viewport_width, output);
        self.append_selection_cursor(
            page.skull[0],
            page.skull[1],
            0,
            self.cursor_id,
            output,
        );
        self.fallback.append_sprites(output);
        let _ = self.fallback.set_visible(self.cursor_id, false);
    }

    pub(super) fn hide_main_fallback(&mut self) {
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

    fn append_item_pictures(&mut self, output: &mut Vec<ScreenSprite>) {
        for id in self.label_ids {
            let _ = self.fallback.set_visible(id, false);
        }
        for (row, &item) in self.main_items.iter().enumerate() {
            let origin = [MAIN_ITEM_X, self.item_y(row)];
            let picture = self.labels.get(item).copied().flatten();
            if !append_picture(picture, origin, output)
                && let Some(id) = self.label_ids.get(item).copied()
            {
                let _ = self.fallback.set_position(id, origin);
                let _ = self.fallback.set_visible(id, true);
            }
        }
    }

    fn advance_skull(&mut self, elapsed: f32) {
        self.skull_elapsed += elapsed.max(0.0);
        self.quit_clock = (self.quit_clock + elapsed.max(0.0)) % QUIT_CYCLE;
        while self.skull_elapsed >= SKULL_FRAME_SECONDS {
            self.skull_elapsed -= SKULL_FRAME_SECONDS;
            self.skull_frame = (self.skull_frame + 1) % self.skulls.len();
        }
    }

    pub(super) fn append_selection_cursor(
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
    pub(super) fn hit_skill(&self, point: [f32; 2]) -> Option<usize> {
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

    pub(super) fn hit_episode(&self, point: [f32; 2]) -> Option<usize> {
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

    pub(super) fn hit_item(&self, point: [f32; 2]) -> Option<usize> {
        self.main_items.iter().enumerate().find_map(|(row, &index)| {
            let picture = self.labels.get(index).copied().flatten();
            let y = self.item_y(row);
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
                .then_some(row)
        })
    }
}

/// A full-screen page, centred. Art wider than 320 keeps its width so it can
/// fill a wide screen, shrunk whole when the viewport is narrower, as
/// Helion draws it.
pub(crate) fn append_full_screen_picture(
    picture: ScreenPicture,
    viewport_width: f32,
    output: &mut Vec<ScreenSprite>,
) {
    let width = f32::from(picture.width);
    let fit = (viewport_width / width).min(1.0);
    output.push(ScreenSprite {
        image: picture.image,
        position: [
            (320.0 - width * fit) * 0.5,
            (200.0 - f32::from(picture.height) * fit) * 0.5,
        ],
        scale: [fit, fit],
        shade: ScreenShade::Plain,
        framed: false,
    });
}

pub(super) fn append_picture(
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
        shade: ScreenShade::Plain,
        framed: false,
    });
    true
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

pub(super) fn confirm_hit(point: [f32; 2]) -> Option<bool> {
    (point[0] >= 96.0
        && point[0] < 224.0
        && point[1] >= 108.0
        && point[1] < 126.0)
        .then_some(point[0] >= 160.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(width: u16, viewport_width: f32) -> ([f32; 2], [f32; 2]) {
        let picture =
            ScreenPicture { image: 0, width, height: 200, offset: [0, 0] };
        let mut output = Vec::new();
        append_full_screen_picture(picture, viewport_width, &mut output);
        let sprite = output.first().copied().unwrap_or_else(|| unreachable!());
        (sprite.position, sprite.scale)
    }

    #[test]
    fn wide_art_fills_a_wide_screen_and_shrinks_whole_on_a_narrow_one() {
        assert_eq!(placed(320, 426.0), ([0.0, 0.0], [1.0, 1.0]));
        assert_eq!(placed(426, 426.0), ([-53.0, 0.0], [1.0, 1.0]));
        let (position, scale) = placed(640, 320.0);
        assert_eq!(scale, [0.5, 0.5]);
        assert_eq!(position, [0.0, 50.0]);
    }
}
