//! Lays out the intermission and finale pages.

use redlink_definitions::{CastFrame, FinaleDefinition, FinaleKind};
use redlink_engine::{CastCall, IntermissionMap, StatsCount};
use redlink_render::ScreenShade;
use redlink_resources::{LumpName, Translucency};

use super::Session;
use super::intermission::{PageArt, StoryBackdrop};
use crate::map_progression;
use crate::screen::ScreenPicture;
use crate::ui::{FittedText, ScreenUi, ScreenUiBuilder};

/// Where the tallies and times sit. Source: `SP_STATSX`, `SP_STATSY`,
/// `SP_TIMEX`, `SP_TIMEY`.
const STATS_LEFT: f32 = 50.0;
const STATS_TOP: f32 = 50.0;
const TIME_LEFT: f32 = 16.0;
const TIME_TOP: f32 = 168.0;

/// The page area the finale text's flat covers, top-left then bottom-right:
/// the 320 by 200 page and beyond it every side a wide or tall screen
/// shows, as the original tiles the whole screen.
const FINALE_FLAT_REACH: [[f32; 2]; 2] = [[-320.0, -200.0], [640.0, 400.0]];

/// Top-left corners of the tiles of a `width` by `height` flat across
/// [`FINALE_FLAT_REACH`], aligned to the page's corner.
fn flat_tiles(width: u16, height: u16) -> impl Iterator<Item = [f32; 2]> {
    let [width, height] = [width, height].map(|size| f32::from(size.max(1)));
    let [[left, top], [right, bottom]] = FINALE_FLAT_REACH;
    let span = |from: f32, to: f32, size: f32| {
        (from / size).floor() as i16..(to / size).ceil() as i16
    };
    span(top, bottom, height).flat_map(move |row| {
        span(left, right, width).map(move |column| {
            [f32::from(column) * width, f32::from(row) * height]
        })
    })
}

/// Centres a background in the 320-wide frame; wider art overhangs both
/// sides to fill a wide screen.
fn background_origin(background: ScreenPicture) -> [f32; 2] {
    [(320.0 - f32::from(background.width)) * 0.5, 0.0]
}

/// Where a picture of a WAD's page starts, whose own offsets count as in
/// `V_DrawPatch`.
fn placed(picture: ScreenPicture, position: [i32; 2]) -> [f32; 2] {
    let [x, y] = picture.offset.map(f32::from);
    [position[0] as f32 - x, position[1] as f32 - y]
}

/// The pictures of the bunny's page: two that scroll by from left to right,
/// and those that close it.
struct BunnyPage {
    left: Option<ScreenPicture>,
    /// How far to the left of the right picture it starts.
    left_reach: f32,
    right: Option<ScreenPicture>,
    closing: Vec<Option<ScreenPicture>>,
    closing_at: [f32; 2],
    /// Whether the pictures go on beyond the page of 320 by 200.
    fills_wide_screens: bool,
}

impl BunnyPage {
    /// What shows after `tics`, and where.
    fn at(&self, tics: u32) -> impl Iterator<Item = (ScreenPicture, [f32; 2])> {
        let tics = i32::try_from(tics).unwrap_or(i32::MAX);
        let scrolled = (320 - (tics - 230) / 2).clamp(0, 320) as f32;
        let seam = 320.0 - scrolled;
        let left = self.left.map(|it| (it, [seam - self.left_reach, 0.0]));
        let right = self.right.map(|it| (it, [seam, 0.0]));
        let stage = usize::try_from((tics - 1180) / 5).unwrap_or(0);
        let closing = self
            .closing
            .get(stage.min(self.closing.len().saturating_sub(1)))
            .copied()
            .flatten()
            .filter(|_| tics >= 1130)
            .map(|it| {
                let [x, y] = it.offset.map(f32::from);
                (it, [self.closing_at[0] - x, self.closing_at[1] - y])
            });
        [left, right, closing].into_iter().flatten()
    }
}

/// Where a member of the cast is drawn. A mirrored one is mirrored about the
/// place it stands on.
fn cast_origin(picture: ScreenPicture, mirrored: bool) -> [f32; 2] {
    let [x, y] = picture.offset.map(f32::from);
    let x = if mirrored { f32::from(picture.width) - x } else { x };
    [160.0 - x, 170.0 - y]
}

/// Where the first title row starts. Source: `WI_TITLEY`.
const FIRST_TITLE_ROW: f32 = 2.0;

/// Whether a level's title picture fills the page, as those that serve as
/// the page themselves do, over an empty background.
fn is_title_page(name_height: u16) -> bool {
    name_height >= 200
}

/// The top of a level's title picture that belongs in `row`. One that fills
/// the page starts at the page's top.
fn title_top(name_height: u16, row: f32) -> f32 {
    if is_title_page(name_height) { 0.0 } else { row }
}

/// Both WI_drawLF and WI_drawEL use the level name's height for spacing. A
/// title that fills the page takes up no row.
fn second_title_row(name_height: u16) -> f32 {
    if is_title_page(name_height) {
        return FIRST_TITLE_ROW;
    }
    FIRST_TITLE_ROW + (f32::from(name_height) * 1.25).floor()
}

/// Draws the first picture that fits the page at a level's spot. Source:
/// `WI_drawOnLnode`.
fn add_on_spot(
    builder: &mut ScreenUiBuilder,
    [x, y]: [i16; 2],
    pictures: &[Option<ScreenPicture>],
) {
    let fitting = pictures.iter().flatten().find(|picture| {
        let left = i32::from(x) - i32::from(picture.offset[0]);
        let top = i32::from(y) - i32::from(picture.offset[1]);
        left >= 0
            && top >= 0
            && left + i32::from(picture.width) < 320
            && top + i32::from(picture.height) < 200
    });
    if let Some(picture) = fitting {
        let [left, top] = [x - picture.offset[0], y - picture.offset[1]];
        builder.picture(*picture, [f32::from(left), f32::from(top)]);
    }
}

/// Where a story starts, and the height of its lines. Source: `F_TextWrite`.
const STORY_START: [f32; 2] = [10.0, 10.0];
const STORY_LINE: f32 = 11.0;
/// The room it has, to the edges of the page. All stories of the original
/// fit.
const STORY_SIZE: [f32; 2] = [310.0, 190.0];

/// The height of a line of a level's title drawn as text.
const TITLE_LINE: f32 = 9.0;

impl Session {
    /// The picture of a level's title.
    fn title_picture(&self, map: LumpName) -> Option<ScreenPicture> {
        let name = map_progression::map_title_picture(self.definitions(), map)?;
        self.screen_pictures.as_ref()?.get(name)
    }

    /// The title and author that `UMAPINFO` gives a level, for a page without
    /// its title picture. They leave the tallies their place.
    fn title_lines(&self, map: LumpName) -> Option<FittedText> {
        let entry = self.definitions().map_entry(map.as_str())?;
        let mut text = entry.title.clone()?;
        if let Some(author) = &entry.author {
            text = format!("{text}\n{author}");
        }
        let finished = self.picture("WIF").map_or(16, |it| it.height);
        let height = STATS_TOP - FIRST_TITLE_ROW - f32::from(finished);
        let font = self.screen_pictures.as_ref()?.font();
        Some(font.fit(&text, [320.0, height], TITLE_LINE))
    }

    /// The title to show for a level that has neither a picture nor lines.
    fn plain_title(&self, map: LumpName) -> String {
        self.resources
            .as_ref()
            .and_then(|resources| resources.map_title(map.as_str()))
            .unwrap_or_else(|| map.as_str().to_owned())
            .to_uppercase()
    }

    pub(super) fn build_stats_ui(
        &self,
        map: LumpName,
        stats: &StatsCount,
        art: PageArt<'_>,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font.clone());
        self.add_background(&mut builder, art);
        let finish = self.picture("WIF");
        let title_bottom = if let Some(title) = self.title_picture(map) {
            builder.picture(
                title,
                [
                    160.0 - f32::from(title.width) * 0.5,
                    title_top(title.height, FIRST_TITLE_ROW),
                ],
            );
            second_title_row(title.height)
        } else if let Some(lines) = self.title_lines(map) {
            let top = [160.0, FIRST_TITLE_ROW];
            builder.centered_lines(&lines, top, TITLE_LINE).max(18.0)
        } else {
            builder.centered_text(&self.plain_title(map), [160.0, 2.0]);
            18.0
        };
        if let Some(finish) = finish {
            builder.picture(
                finish,
                [160.0 - f32::from(finish.width) * 0.5, title_bottom],
            );
        }
        // One and a half digits a row. Source: `WI_drawStats`.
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
        art: PageArt<'_>,
        pointer_on: bool,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font);
        self.add_background(&mut builder, art);
        if let Some(map) = art.episode_map {
            self.add_locations(&mut builder, map, pointer_on);
        }
        if let Some(entering) = self.picture("WIENTER") {
            builder.picture(
                entering,
                [160.0 - f32::from(entering.width) * 0.5, 2.0],
            );
        }
        if let Some(destination) = destination {
            if let Some(title) = self.title_picture(destination) {
                builder.picture(
                    title,
                    [
                        160.0 - f32::from(title.width) * 0.5,
                        title_top(title.height, second_title_row(title.height)),
                    ],
                );
            } else if let Some(lines) = self.title_lines(destination) {
                let entering =
                    self.picture("WIENTER").map_or(16, |it| it.height);
                let top = [160.0, second_title_row(entering)];
                builder.centered_lines(&lines, top, TITLE_LINE);
            } else {
                let title = self.plain_title(destination);
                builder.centered_text(&title, [160.0, 34.0]);
            }
        }
        Some(builder.build())
    }

    /// Draws what is behind a page between levels, with the animations of the
    /// episode's map or of a WAD.
    fn add_background(&self, builder: &mut ScreenUiBuilder, art: PageArt<'_>) {
        if let Some(background) = art.background {
            builder.picture(background, background_origin(background));
        }
        if let Some(map) = art.episode_map {
            for (name, position) in map.animation_pictures() {
                if let Some(picture) = self.picture(&name) {
                    builder.picture(picture, position.map(f32::from));
                }
            }
        }
        let pictures = art.interlevel.into_iter().flat_map(|it| it.pictures());
        for (name, position) in pictures {
            if let Some(picture) =
                self.screen_pictures.as_ref().and_then(|it| it.get(name))
            {
                builder.picture(picture, placed(picture, position));
            }
        }
    }

    /// Splats the finished levels and points at the one entered. Source:
    /// `WI_drawShowNextLoc`.
    fn add_locations(
        &self,
        builder: &mut ScreenUiBuilder,
        map: &IntermissionMap,
        pointer_on: bool,
    ) {
        let splat = self.picture("WISPLAT");
        for spot in map.finished_spots() {
            add_on_spot(builder, spot, &[splat]);
        }
        if pointer_on && let Some(spot) = map.entered_spot() {
            let pointers = [self.picture("WIURH0"), self.picture("WIURH1")];
            add_on_spot(builder, spot, &pointers);
        }
    }

    pub(super) fn build_finale_ui(
        &self,
        background: Option<ScreenPicture>,
        endgame: bool,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font);
        if let Some(background) = background {
            builder.picture(background, background_origin(background));
        }
        if endgame {
            builder.centered_text("THE END", [160.0, 12.0]);
        }
        Some(builder.build())
    }

    /// The part `typed` of a story over its flat or picture. Source:
    /// `F_TextWrite`. A story that does not fit the page shrinks, and if that
    /// is not enough scrolls as it is typed.
    pub(super) fn build_story_ui(
        &self,
        backdrop: Option<StoryBackdrop>,
        story: &str,
        typed: &str,
    ) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font.clone());
        match backdrop {
            Some(StoryBackdrop::Flat(flat)) => {
                for origin in flat_tiles(flat.width, flat.height) {
                    builder.picture(flat, origin);
                }
            }
            Some(StoryBackdrop::Picture(picture)) => {
                builder.picture(picture, background_origin(picture));
            }
            None => {}
        }
        let shown = font
            .fit_lines(story, STORY_SIZE, STORY_LINE)
            .typed(typed)
            .scrolled(STORY_SIZE[1], STORY_LINE);
        builder.text_lines(&shown, STORY_START, STORY_LINE);
        Some(builder.build())
    }

    /// Scrolls from the bunny's second picture to its first, then spells
    /// out the end. A WAD's own ending has other pictures. Source:
    /// `F_BunnyScroll`.
    pub(super) fn build_bunny_ui(
        &self,
        own: Option<&FinaleDefinition>,
        tics: u32,
    ) -> Option<ScreenUi> {
        let pictures = self.screen_pictures.as_ref()?;
        let page = match own.map(|own| (&own.kind, own.background)) {
            Some((FinaleKind::BunnyScroll(bunny), right)) => {
                let both =
                    [bunny.other_picture, right].map(|it| pictures.get(it));
                let [left, right] = both;
                BunnyPage {
                    left,
                    left_reach: left.map_or(320.0, |it| f32::from(it.width)),
                    right,
                    fills_wide_screens: both
                        .iter()
                        .all(|it| it.is_some_and(|it| it.width > 320)),
                    closing: bunny
                        .closing_pictures
                        .iter()
                        .map(|&it| pictures.get(it))
                        .collect(),
                    closing_at: bunny.position.map(|it| it as f32),
                }
            }
            _ => BunnyPage {
                left: self.picture("PFUB2"),
                left_reach: 320.0,
                fills_wide_screens: false,
                right: self.picture("PFUB1"),
                closing: (0..=6)
                    .map(|stage| self.picture(&format!("END{stage}")))
                    .collect(),
                closing_at: [
                    (320.0 - 13.0 * 8.0) / 2.0,
                    (200.0 - 8.0 * 8.0) / 2.0,
                ],
            },
        };
        let mut builder = ScreenUiBuilder::new(pictures.font());
        if !page.fills_wide_screens {
            builder.framed();
        }
        for (picture, origin) in page.at(tics) {
            builder.picture(picture, origin);
        }
        Some(builder.build())
    }

    /// The cast member over its background, front on, its name beneath.
    /// Source: `F_CastDrawer`.
    pub(super) fn build_cast_ui(&self, cast: &CastCall) -> Option<ScreenUi> {
        let font = self.screen_pictures.as_ref()?.font();
        let mut builder = ScreenUiBuilder::new(font);
        let background = map_progression::cast_background(self.definitions())
            .and_then(|name| self.screen_pictures.as_ref()?.get(name));
        if let Some(background) = background {
            builder.picture(background, background_origin(background));
        }
        let rotation = cast.sprite_frame().and_then(|(sprite, frame)| {
            self.resources.as_ref()?.sprite_rotation(sprite, frame, 1)
        });
        if let Some(rotation) = rotation
            && let Some(picture) = self.picture(rotation.lump.as_str())
        {
            let [x, y] = picture.offset.map(f32::from);
            let origin = [160.0 - x, 170.0 - y];
            if rotation.flipped {
                builder.mirrored_picture(picture, origin);
            } else {
                builder.picture(picture, origin);
            }
        }
        builder.centered_text(cast.name(), [160.0, 180.0]);
        Some(builder.build())
    }

    /// A frame of a WAD's own cast over its background, with the name of who
    /// it is beneath. Without `shares` it is solid.
    pub(super) fn build_own_cast_ui(
        &self,
        background: Option<ScreenPicture>,
        name: &str,
        frame: &CastFrame,
        shares: Option<Translucency>,
    ) -> Option<ScreenUi> {
        let pictures = self.screen_pictures.as_ref()?;
        let mut builder = ScreenUiBuilder::new(pictures.font());
        if let Some(background) = background {
            builder.picture(background, background_origin(background));
        }
        if let Some(it) = pictures.get_in(frame.picture, frame.translation) {
            let origin = cast_origin(it, frame.mirrored);
            let id = if frame.mirrored {
                builder.mirrored_picture(it, origin)
            } else {
                builder.picture(it, origin)
            };
            if let Some(shares) = shares {
                builder.shade_picture(id, ScreenShade::Translucent(0, shares));
            }
        }
        builder.centered_text(name, [160.0, 180.0]);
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

#[cfg(test)]
mod tests {
    use super::{BunnyPage, cast_origin};
    use crate::screen::ScreenPicture;

    use super::{flat_tiles, second_title_row, title_top};

    #[test]
    fn intermission_titles_use_whole_rows_even_for_replacement_art() {
        assert_eq!(second_title_row(12), 17.0);
        assert_eq!(second_title_row(15), 20.0);
        assert_eq!(second_title_row(16), 22.0);
        assert_eq!(title_top(16, 22.0), 22.0);
    }

    #[test]
    fn a_title_that_fills_the_page_starts_at_its_top() {
        assert_eq!(title_top(200, second_title_row(200)), 0.0);
        assert_eq!(second_title_row(200), 2.0);
    }

    #[test]
    fn the_finale_flat_fills_a_wide_screen_from_the_page_corner() {
        let tiles: Vec<_> = flat_tiles(64, 64).collect();
        assert!(tiles.contains(&[0.0, 0.0]));
        // A 16:9 screen shows the page from x -53.5 to 373.5.
        let covers = |x: f32, y: f32| {
            tiles.iter().any(|&[left, top]| {
                (left..left + 64.0).contains(&x)
                    && (top..top + 64.0).contains(&y)
            })
        };
        for (x, y) in [(-53.5, 0.0), (373.4, 199.9), (-200.0, -100.0)] {
            assert!(covers(x, y), "{x}, {y}");
        }
    }

    const fn picture(
        image: u32,
        width: u16,
        offset: [i16; 2],
    ) -> ScreenPicture {
        ScreenPicture { image, width, height: 200, offset }
    }

    /// The images that show after some tics, and their left edges.
    fn bunny(page: &BunnyPage, tics: u32) -> Vec<(u32, f32)> {
        page.at(tics).map(|(it, [x, _])| (it.image, x)).collect()
    }

    #[test]
    fn the_bunnys_page_scrolls_and_then_closes() {
        let page = BunnyPage {
            left: Some(picture(1, 426, [0; 2])),
            left_reach: 426.0,
            right: Some(picture(2, 426, [0; 2])),
            closing: vec![
                Some(picture(3, 104, [0; 2])),
                None,
                Some(picture(5, 104, [4, 0])),
            ],
            closing_at: [108.0, 68.0],
            fills_wide_screens: true,
        };
        assert_eq!(bunny(&page, 0), [(1, -426.0), (2, 0.0)]);
        assert_eq!(bunny(&page, 550), [(1, -266.0), (2, 160.0)]);
        let end = [(1, -106.0), (2, 320.0)];
        assert_eq!(bunny(&page, 1129), end);
        // Wide pictures cover a 16:9 screen, 427 across, all the way.
        assert_eq!(bunny(&page, 1130), [end[0], end[1], (3, 108.0)]);
        assert_eq!(bunny(&page, 1185), end);
        assert_eq!(bunny(&page, 1190), [end[0], end[1], (5, 104.0)]);
        assert_eq!(bunny(&page, 9000), [end[0], end[1], (5, 104.0)]);
    }

    #[test]
    fn a_mirrored_cast_member_stands_where_the_other_does() {
        let walker = picture(1, 50, [20, 60]);
        assert_eq!(cast_origin(walker, false), [140.0, 110.0]);
        assert_eq!(cast_origin(walker, true), [130.0, 110.0]);
    }
}
