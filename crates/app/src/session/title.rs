//! The title screen's cycle of pages.

use redlink_definitions::TitlePage;
use redlink_render::ScreenSprite;
use redlink_resources::{DemoLoopPage, LumpName};

use super::{Session, SessionState};
use crate::screen::ScreenPicture;

const TICS_PER_SECOND: f32 = 35.0;

/// The title screen's page cycle. Source: `D_PageTicker`, `D_DoAdvanceDemo`.
pub(super) struct TitleState {
    pages: Vec<Page>,
    /// Whether a WAD lists the pages, instead of the original.
    own: bool,
    page: usize,
    remaining_seconds: f32,
    /// The page's picture; the screen stays black when it is missing.
    picture: Option<ScreenPicture>,
    /// The song of a WAD's page that started last.
    song: Option<LumpName>,
    /// How many times a song has started since the first page. The
    /// original's starts over each time the title picture comes round.
    /// Source: `D_DoAdvanceDemo`.
    music_starts: u32,
    /// Whether the page that just ended melts into the one shown.
    melts: bool,
}

/// A page of the cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Page {
    picture: LumpName,
    seconds: f32,
    /// What it starts. The original's pages only have it where the title
    /// music starts over.
    song: PageSong,
    melts: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PageSong {
    /// What plays goes on.
    None,
    /// The title music of the game.
    Title,
    Own(LumpName),
}

/// The original's pages: each showing of the first one's picture starts the
/// title music over.
fn classic_pages(pages: &[TitlePage]) -> Vec<Page> {
    let title = pages.first().map(|page| page.picture);
    pages
        .iter()
        .filter_map(|page| {
            Some(Page {
                picture: LumpName::parse(page.picture).ok()?,
                seconds: f32::from(page.tics) / TICS_PER_SECOND,
                song: if Some(page.picture) == title {
                    PageSong::Title
                } else {
                    PageSong::None
                },
                melts: false,
            })
        })
        .collect()
}

fn own_page(page: &DemoLoopPage) -> Page {
    Page {
        picture: page.picture,
        seconds: page.tics as f32 / TICS_PER_SECOND,
        song: page.song.map_or(PageSong::None, PageSong::Own),
        melts: page.melts,
    }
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

    /// Shows the first title page: a WAD's own, or the edition's. Source:
    /// `D_StartTitle`.
    pub(super) fn start_title(&mut self) {
        let resources = self.resources.as_ref();
        let own = resources.map_or(&[][..], |it| it.demo_loop());
        let pages = if own.is_empty() {
            let profile = resources.and_then(|it| it.base_iwad_profile());
            classic_pages(profile.map_or(&[][..], |it| it.title_pages))
        } else {
            own.iter().map(own_page).collect()
        };
        let mut state = TitleState::new(pages, !own.is_empty());
        state.picture = self.page_picture(&state);
        self.state = SessionState::Title(Box::new(state));
    }

    fn page_picture(&self, state: &TitleState) -> Option<ScreenPicture> {
        let page = state.pages.get(state.page)?;
        self.screen_pictures.as_ref()?.get(page.picture)
    }

    /// Counts down the shown page and turns to the next when its time is
    /// up, whether or not the menu is open.
    pub(super) fn advance_title(&mut self, elapsed: f32) {
        let SessionState::Title(state) = &mut self.state else { return };
        if !state.advance(elapsed) {
            return;
        }
        let SessionState::Title(state) = &self.state else { return };
        let picture = self.page_picture(state);
        if let SessionState::Title(state) = &mut self.state {
            state.picture = picture;
        }
    }

    /// Whether the title page that just ended melts into the next. Under an
    /// open menu it does not, as the menu would melt with it.
    pub(super) fn take_title_melt(&mut self) -> bool {
        let menu_open = self.menu_open();
        let SessionState::Title(state) = &mut self.state else { return false };
        std::mem::take(&mut state.melts) && !menu_open
    }
}

impl TitleState {
    fn new(pages: Vec<Page>, own: bool) -> Self {
        let first = pages.first();
        Self {
            remaining_seconds: first.map_or(f32::INFINITY, |it| it.seconds),
            song: match first.map(|it| it.song) {
                Some(PageSong::Own(song)) => Some(song),
                _ => None,
            },
            pages,
            own,
            page: 0,
            picture: None,
            music_starts: 0,
            melts: false,
        }
    }

    /// Counts down the shown page, and turns to the next one when its time
    /// is up. Returns whether it did.
    fn advance(&mut self, elapsed: f32) -> bool {
        self.remaining_seconds -= elapsed;
        if self.remaining_seconds > 0.0 || self.pages.is_empty() {
            return false;
        }
        let ended = self.pages.get(self.page);
        self.melts = ended.is_some_and(|page| page.melts);
        self.page = (self.page + 1) % self.pages.len();
        let Some(page) = self.pages.get(self.page) else { return false };
        if page.song != PageSong::None {
            self.music_starts += 1;
        }
        if let PageSong::Own(song) = page.song {
            self.song = Some(song);
        }
        self.remaining_seconds += page.seconds;
        true
    }

    /// Whether a WAD lists the pages, and so says what plays.
    pub(super) const fn is_own(&self) -> bool {
        self.own
    }

    /// The song that a WAD's page started last.
    pub(super) const fn song(&self) -> Option<LumpName> {
        self.song
    }

    /// Counts the songs' starts, so that the same one can start over.
    pub(super) const fn music_starts(&self) -> u32 {
        self.music_starts
    }
}

#[cfg(test)]
mod tests {
    use redlink_definitions::COMMERCIAL_TITLE_PAGES;

    use super::*;

    #[test]
    fn each_showing_of_the_title_picture_starts_the_music_over() {
        let pages = classic_pages(COMMERCIAL_TITLE_PAGES);
        let mut state = TitleState::new(pages, false);
        let mut starts = Vec::new();
        for _ in 0..4 {
            assert!(state.advance(f32::from(u16::MAX)));
            assert!(!state.melts);
            let picture = state.pages[state.page].picture;
            starts.push((picture.as_str().to_owned(), state.music_starts()));
        }
        let expected =
            [("CREDIT", 0), ("TITLEPIC", 1), ("TITLEPIC", 2), ("CREDIT", 2)];
        assert_eq!(starts, expected.map(|(it, count)| (it.to_owned(), count)));
    }

    #[test]
    fn a_wads_pages_start_their_songs_and_melt_as_it_says() {
        let name = |name: &str| LumpName::parse(name).unwrap();
        let page = |picture, song: Option<&'static str>, melts| {
            let song = song.map(name);
            own_page(&DemoLoopPage {
                picture: name(picture),
                song,
                tics: 35,
                melts,
            })
        };
        let pages = vec![
            page("ONE", Some("D_ONE"), true),
            page("TWO", None, false),
            page("THREE", Some("D_THREE"), false),
        ];
        let mut state = TitleState::new(pages, true);
        assert_eq!(state.song(), Some(name("D_ONE")));
        assert!(!state.advance(0.5));
        let mut turns = Vec::new();
        for _ in 0..3 {
            assert!(state.advance(1.0));
            let song = state.song().unwrap().as_str().to_owned();
            turns.push((state.melts, song, state.music_starts()));
        }
        let expected =
            [(true, "D_ONE", 0), (false, "D_THREE", 1), (false, "D_ONE", 2)];
        assert_eq!(
            turns,
            expected.map(|(melts, it, starts)| (melts, it.to_owned(), starts))
        );
    }
}
