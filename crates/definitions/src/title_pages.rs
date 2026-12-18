//! The title screen's page cycles. Source: `D_DoAdvanceDemo`. Redlink plays
//! no demos, so only the pages between them remain.

/// A full-screen picture and how many tics it shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TitlePage {
    /// Picture lump name displayed for this title page.
    pub picture: &'static str,
    /// Duration the page remains visible, in game tics.
    pub tics: u16,
}

const fn page(picture: &'static str, tics: u16) -> TitlePage {
    TitlePage { picture, tics }
}

/// Shareware and registered Doom.
pub const REGISTERED_TITLE_PAGES: &[TitlePage] =
    &[page("TITLEPIC", 170), page("CREDIT", 200), page("HELP2", 200)];

/// The Ultimate Doom, which shows the credits in place of the order page.
pub const RETAIL_TITLE_PAGES: &[TitlePage] =
    &[page("TITLEPIC", 170), page("CREDIT", 200), page("CREDIT", 200)];

/// Doom II, TNT and Plutonia, whose title lasts as long as its music.
pub const COMMERCIAL_TITLE_PAGES: &[TitlePage] =
    &[page("TITLEPIC", 385), page("CREDIT", 200), page("TITLEPIC", 385)];
