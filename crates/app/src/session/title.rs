use redlink_definitions::TitlePage;
use redlink_render::ScreenSprite;

use super::{Session, SessionState};
use crate::menu::append_full_screen_picture;
use crate::screen::ScreenPicture;

const TICS_PER_SECOND: f32 = 35.0;

/// The title screen's page cycle. Source: `D_PageTicker`, `D_DoAdvanceDemo`.
pub(super) struct TitleState {
    pages: &'static [TitlePage],
    page: usize,
    remaining_seconds: f32,
    /// The page's picture; the screen stays black when it is missing.
    picture: Option<ScreenPicture>,
}

impl TitleState {
    /// Places the page as the Read This pages are: centred and pillarboxed.
    pub(super) fn append(
        &self,
        viewport_width: f32,
        output: &mut Vec<ScreenSprite>,
    ) {
        if let Some(picture) = self.picture {
            append_full_screen_picture(picture, viewport_width, output);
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
        }));
    }

    /// Counts down the shown page and turns to the next when its time is
    /// up, whether or not the menu is open.
    pub(super) fn advance_title(&mut self, elapsed: f32) {
        let SessionState::Title(state) = &mut self.state else { return };
        state.remaining_seconds -= elapsed;
        if state.remaining_seconds > 0.0 || state.pages.is_empty() {
            return;
        }
        state.page = (state.page + 1) % state.pages.len();
        let page = state.pages.get(state.page).copied();
        state.remaining_seconds += page_seconds(page.as_ref());
        let picture = page.and_then(|page| self.picture(page.picture));
        if let SessionState::Title(state) = &mut self.state {
            state.picture = picture;
        }
    }
}

fn page_seconds(page: Option<&TitlePage>) -> f32 {
    page.map_or(f32::INFINITY, |page| f32::from(page.tics) / TICS_PER_SECOND)
}
