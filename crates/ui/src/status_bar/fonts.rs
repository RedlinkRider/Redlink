//! The fonts of status bars.

use redlink_resources::{GlyphSpacing, LumpName, StatusBarFont};

use crate::{ScreenPicture, ScreenPictures};

/// A letter or digit. Its name leads to the same one in other colors.
#[derive(Clone, Copy, Debug)]
pub(super) struct Glyph {
    pub name: LumpName,
    pub picture: ScreenPicture,
}

impl Glyph {
    fn find(name: &str, pictures: &ScreenPictures) -> Option<Self> {
        let name = LumpName::parse(name).ok()?;
        Some(Self { name, picture: pictures.get(name)? })
    }
}

/// How much room letters take.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cell {
    /// The width of every letter, if they do not take their own.
    pub width: Option<f32>,
    /// The height of the largest one.
    pub height: f32,
}

impl Cell {
    fn new(
        spacing: GlyphSpacing,
        zero: Option<Glyph>,
        glyphs: impl Iterator<Item = Glyph>,
    ) -> Self {
        let (mut widest, mut height) = (0, 0);
        for Glyph { picture, .. } in glyphs {
            widest = widest.max(picture.width);
            height = height.max(picture.height);
        }
        let width = match spacing {
            GlyphSpacing::Zero => zero.map(|zero| zero.picture.width),
            GlyphSpacing::Widest => Some(widest),
            GlyphSpacing::Own => None,
        };
        Self { width: width.map(f32::from), height: f32::from(height) }
    }

    pub(super) fn letter(self, glyph: Option<Glyph>) -> Letter {
        let own = || glyph.map_or(SPACE, |it| f32::from(it.picture.width));
        let width = self.width.unwrap_or_else(own);
        Letter { glyph, width, colors: None }
    }
}

/// A letter or digit in a row, or the gap where its font has none.
#[derive(Clone, Copy, Debug)]
pub(super) struct Letter {
    pub glyph: Option<Glyph>,
    pub width: f32,
    /// The table that gives it other colors than the rest.
    pub colors: Option<LumpName>,
}

impl Letter {
    /// A gap between two parts of a line.
    pub(super) const fn gap(width: f32) -> Self {
        Self { glyph: None, width, colors: None }
    }
}

/// The width of a space.
const SPACE: f32 = 4.0;
/// The letters that a font for texts can have: `!` to `_`. Small ones look
/// like capitals.
const LETTERS: std::ops::RangeInclusive<u8> = b'!'..=b'_';
/// How the names of Doom's own letters start.
const CLASSIC_LETTERS: &str = "STCFN";

/// The names of the pictures of a font for texts.
pub(super) fn letter_names(stem: &str) -> impl Iterator<Item = LumpName> {
    LETTERS.filter_map(move |code| {
        LumpName::parse(&format!("{stem}{code:03}")).ok()
    })
}

/// Those of Doom's own small letters, for fonts that have no pictures.
pub(super) fn classic_letter_names() -> impl Iterator<Item = LumpName> {
    letter_names(CLASSIC_LETTERS)
}

/// A font for texts.
#[derive(Clone, Debug)]
pub(super) struct TextFont {
    /// By code, from the first of [`LETTERS`] on.
    letters: Vec<Option<Glyph>>,
    pub cell: Cell,
}

impl TextFont {
    /// Without a single picture, it has Doom's own small letters.
    pub(super) fn new(font: &StatusBarFont, pictures: &ScreenPictures) -> Self {
        let find = |stem: &str| -> Vec<_> {
            LETTERS
                .map(|code| Glyph::find(&format!("{stem}{code:03}"), pictures))
                .collect()
        };
        let mut letters = find(&font.stem);
        if letters.iter().all(Option::is_none) {
            letters = find(CLASSIC_LETTERS);
        }
        let zero = letters.get(usize::from(b'0' - LETTERS.start()));
        let zero = zero.copied().flatten();
        let all = letters.iter().copied().flatten();
        Self { cell: Cell::new(font.spacing, zero, all), letters }
    }

    /// The letters of a line of text, in other colors if `colors` names some.
    pub(super) fn line(
        &self,
        text: &str,
        colors: Option<LumpName>,
    ) -> Vec<Letter> {
        let letter = |letter: char| {
            let code = u8::try_from(letter.to_ascii_uppercase()).ok()?;
            let place = code.checked_sub(*LETTERS.start())?;
            self.letters.get(usize::from(place)).copied().flatten()
        };
        let letters = text.chars().map(|it| self.cell.letter(letter(it)));
        letters.map(|it| Letter { colors, ..it }).collect()
    }
}

/// The names of the pictures of a font for numbers.
pub(super) fn number_glyph_names(stem: &str) -> impl Iterator<Item = LumpName> {
    let digits = (0..10).map(|digit| format!("NUM{digit}"));
    let ends = digits.chain(["MINUS", "PRCNT"].map(str::to_owned));
    ends.filter_map(move |end| LumpName::parse(&format!("{stem}{end}")).ok())
}

/// A font for numbers.
#[derive(Clone, Debug)]
pub(super) struct NumberFont {
    digits: [Option<Glyph>; 10],
    minus: Option<Glyph>,
    percent: Option<Glyph>,
    pub cell: Cell,
}

impl NumberFont {
    pub(super) fn new(font: &StatusBarFont, pictures: &ScreenPictures) -> Self {
        let stem = &font.stem;
        let find = |end: &str| Glyph::find(&format!("{stem}{end}"), pictures);
        let digits: [_; 10] =
            std::array::from_fn(|it| find(&format!("NUM{it}")));
        let [zero, ..] = digits;
        Self {
            digits,
            minus: find("MINUS"),
            percent: find("PRCNT"),
            cell: Cell::new(font.spacing, zero, digits.into_iter().flatten()),
        }
    }

    /// `number` in at most `length` digits, with the minus. What does not fit
    /// shows as the largest number that does, and without a picture of the
    /// minus nothing is below 0.
    pub(super) fn glyphs(
        &self,
        number: i32,
        length: u8,
        percent: bool,
    ) -> Vec<Glyph> {
        let minus = self.minus.filter(|_| number < 0 && length > 1);
        let digits = u32::from(length) - u32::from(minus.is_some());
        let most = 10_u32.checked_pow(digits).map_or(u32::MAX, |it| it - 1);
        let size = match (number < 0, minus) {
            (true, None) => 0,
            _ => number.unsigned_abs().min(most),
        };
        let digits = size.to_string().into_bytes();
        let digits = digits.into_iter().filter_map(|digit| {
            self.digits.get(usize::from(digit - b'0')).copied().flatten()
        });
        let percent = self.percent.filter(|_| percent);
        minus.into_iter().chain(digits).chain(percent).collect()
    }
}
