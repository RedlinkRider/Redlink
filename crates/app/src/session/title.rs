//! The title screen's cycle of pages.

use redlink_definitions::TitlePage;
use redlink_render::ScreenSprite;

use super::{Session, SessionState};
use crate::screen::ScreenPicture;

const TICS_PER_SECOND: f32 = 35.0;

/// The title screen's page cycle. Source: `D_PageTicker`, `D_DoAdvanceDemo`.
pub(super) struct TitleState {
    pages: &'static [TitlePage],
    page: usize,
    remaining_seconds: f32,
    /// The page's picture; the screen stays black when it is missing.
    picture: Option<ScreenPicture>,
    /// How many times the title picture has come round again, each of
    /// which starts the title music over. Source: `D_DoAdvanceDemo`.
    music_starts: u32,
}

impl TitleState {
    /// Places the page as the Read This pages are: centred and pillarboxed.
    pub(super) fn append(
        &self,
        viewport_width: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        if let Some(picture) = self.picture {
            output.push(picture.full_screen_sprite(viewport_width));
        }
    }
}

impl Session {
    pub(crate) fn title_active(&self) -> bool {
        matches!(&self.state, SessionState::Title(_))
    }

    /// Shows the edition's first title page. Source: `D_StartTitle`.
    pub(super) fn start_title(&mut self) {
        let pages = self
            .resources
            .as_ref()
            .and_then(|resources| resources.base_iwad_profile())
            .map_or(&[][..], |profile| profile.title_pages);
        let first = pages.first();
        self.state = SessionState::Title(Box::new(TitleState {
            pages,
            page: 0,
            remaining_seconds: page_seconds(first),
            picture: first.and_then(|page| self.picture(page.picture)),
            music_starts: 0,
        }));
    }

    /// Counts down the shown page and turns to the next when its time is
    /// up, whether or not the menu is open.
    pub(super) fn advance_title(&mut self, elapsed: f32) {
        let SessionState::Title(state) = &mut self.state else { return };
        let Some(page) = state.advance(elapsed) else { return };
        let picture = self.picture(page.picture);
        if let SessionState::Title(state) = &mut self.state {
            state.picture = picture;
        }
    }
}

impl TitleState {
    /// Counts down the shown page and returns the next page when its time
    /// is up. Each showing of the title picture starts the music over.
    fn advance(&mut self, elapsed: f32) -> Option<TitlePage> {
        self.remaining_seconds -= elapsed;
        if self.remaining_seconds > 0.0 || self.pages.is_empty() {
            return None;
        }
        self.page = (self.page + 1) % self.pages.len();
        let page = self.pages.get(self.page).copied();
        if page.map(|page| page.picture)
            == self.pages.first().map(|page| page.picture)
        {
            self.music_starts += 1;
        }
        self.remaining_seconds += page_seconds(page.as_ref());
        page
    }

    /// Counts the title picture's showings, so the music restarts with each.
    pub(super) const fn music_starts(&self) -> u32 {
        self.music_starts
    }
}

fn page_seconds(page: Option<&TitlePage>) -> f32 {
    page.map_or(f32::INFINITY, |page| f32::from(page.tics) / TICS_PER_SECOND)
}

#[cfg(test)]
mod tests {
    use redlink_definitions::COMMERCIAL_TITLE_PAGES;

    use super::*;

    fn title(pages: &'static [TitlePage]) -> TitleState {
        TitleState {
            pages,
            page: 0,
            remaining_seconds: page_seconds(pages.first()),
            picture: None,
            music_starts: 0,
        }
    }

    #[test]
    fn each_showing_of_the_title_picture_starts_the_music_over() {
        let mut state = title(COMMERCIAL_TITLE_PAGES);
        let mut starts = Vec::new();
        for _ in 0..4 {
            let page = state.advance(f32::from(u16::MAX)).unwrap();
            starts.push((page.picture, state.music_starts()));
        }
        assert_eq!(
            starts,
            [("CREDIT", 0), ("TITLEPIC", 1), ("TITLEPIC", 2), ("CREDIT", 2)]
        );
    }
}
