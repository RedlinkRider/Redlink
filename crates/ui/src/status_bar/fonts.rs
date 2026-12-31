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
