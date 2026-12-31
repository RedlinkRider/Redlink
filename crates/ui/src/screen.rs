//! Uploaded screen pictures and the font laid out from them.

use std::collections::HashMap;

use redlink_render::{ScreenShade, ScreenSprite};
use redlink_resources::LumpName;

/// An uploaded picture and its classic draw offsets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScreenPicture {
    pub image: u32,
    pub width: u16,
    pub height: u16,
    /// Subtracted from a draw position, as classic Doom places pictures.
    pub offset: [i16; 2],
}

impl ScreenPicture {
    /// The picture drawn at `origin`, moved by its draw offsets, as the
    /// original's `V_DrawPatch` places it.
    #[must_use]
    pub fn sprite_at(self, origin: [f32; 2], scale: f32) -> ScreenSprite {
        ScreenSprite {
            image: self.image,
            position: [
                origin[0] - f32::from(self.offset[0]) * scale,
                origin[1] - f32::from(self.offset[1]) * scale,
            ],
            scale: [scale, scale],
            shade: ScreenShade::Plain,
            framed: false,
            part: None,
        }
    }

    /// The picture as a full-screen page, centred. Art wider than 320 keeps
    /// its width so it can fill a wide screen, shrunk whole when the viewport
    /// is narrower, as Helion draws it.
    #[must_use]
    pub fn full_screen_sprite(self, viewport_width: f32) -> ScreenSprite {
        let width = f32::from(self.width);
        let fit = (viewport_width / width).min(1.0);
        ScreenSprite {
            image: self.image,
            position: [
                (320.0 - width * fit) * 0.5,
                (200.0 - f32::from(self.height) * fit) * 0.5,
            ],
            scale: [fit, fit],
            shade: ScreenShade::Plain,
            framed: false,
            part: None,
        }
    }
}

/// Available uploaded screen pictures from mounted game resources.
#[derive(Clone, Debug, Default)]
pub struct ScreenPictures {
    pictures: HashMap<LumpName, ScreenPicture>,
    /// By lump and palette translation.
    translated: HashMap<[LumpName; 2], ScreenPicture>,
    border_fill: Option<u32>,
    border_picture: Option<ScreenPicture>,
}

impl ScreenPictures {
    /// Of several pictures with the same name the first one counts.
    #[must_use]
    pub fn new(
        pictures: Vec<(LumpName, ScreenPicture)>,
        border_fill: Option<u32>,
    ) -> Self {
        let border_picture = border_fill.and_then(|image| {
            pictures
                .iter()
                .find(|(_, picture)| picture.image == image)
                .map(|(_, picture)| *picture)
        });
        Self {
            pictures: pictures.into_iter().rev().collect(),
            translated: HashMap::new(),
            border_fill,
            border_picture,
        }
    }

    /// Adds pictures in other colors, each with the names of its lump and of
    /// its palette translation.
    #[must_use]
    pub fn with_translated(
        self,
        translated: Vec<([LumpName; 2], ScreenPicture)>,
    ) -> Self {
        Self { translated: translated.into_iter().rev().collect(), ..self }
    }

    #[must_use]
    pub const fn border_fill(&self) -> Option<u32> {
        self.border_fill
    }

    #[must_use]
    pub const fn border_picture(&self) -> Option<ScreenPicture> {
        self.border_picture
    }

    #[must_use]
    pub fn get(&self, name: LumpName) -> Option<ScreenPicture> {
        self.pictures.get(&name).copied()
    }

    /// The picture in the colors of `translation`, or in its own if there is
    /// none or it cannot be had.
    #[must_use]
    pub fn get_in(
        &self,
        name: LumpName,
        translation: Option<LumpName>,
    ) -> Option<ScreenPicture> {
        translation
            .and_then(|table| self.translated.get(&[name, table]).copied())
            .or_else(|| self.get(name))
    }

    /// Builds a layout font from the available classic Doom glyph pictures.
    #[must_use]
    pub fn font(&self) -> ScreenFont {
        ScreenFont::from_pictures(self)
    }
}

/// Text broken into lines and shrunk until it fits a box.
#[derive(Clone, Debug, PartialEq)]
pub struct FittedText {
    pub lines: Vec<String>,
    /// What to scale the font by, at most 1.
    pub size: f32,
}

impl FittedText {
    /// The lines as far as `typed`, the start of the text they were made of,
    /// goes. Spaces do not count, as breaking lines changes them.
    #[must_use]
    pub fn typed(&self, typed: &str) -> Self {
        let printed = |letter: &char| !letter.is_whitespace();
        let mut left = typed.chars().filter(printed).count();
        let mut lines = Vec::new();
        for line in &self.lines {
            if left == 0 {
                break;
            }
            let shown = line.chars().take_while(|letter| {
                let shows = left > 0;
                left -= usize::from(shows && printed(letter));
                shows
            });
            lines.push(shown.collect());
        }
        Self { lines, size: self.size }
    }

    /// Drops the first lines until no more than `height` is left. `row` is
    /// the height of a line at full size.
    #[must_use]
    pub fn scrolled(mut self, height: f32, row: f32) -> Self {
        let rows = (height / (row * self.size)).floor().max(1.0) as usize;
        self.lines.drain(..self.lines.len().saturating_sub(rows));
        self
    }
}

/// The sizes text may shrink to, from none to the smallest.
const TEXT_SIZES: [f32; 5] = [1.0, 0.875, 0.75, 0.625, 0.5];

/// Layout for classic Doom's variable-width bitmap font.
#[derive(Clone, Debug)]
pub struct ScreenFont {
    glyphs: [Option<ScreenPicture>; 128],
    line_height: u16,
}

impl ScreenFont {
    fn from_pictures(pictures: &ScreenPictures) -> Self {
        let mut glyphs = [None; 128];
        let mut line_height = 8;
        for character in b'!'..=b'~' {
            let Ok(name) = LumpName::parse(&format!("STCFN{character:03}"))
            else {
                continue;
            };
            let Some(glyph) = pictures.get(name) else {
                continue;
            };
            if let Some(slot) = glyphs.get_mut(usize::from(character)) {
                *slot = Some(glyph);
            }
            line_height = line_height.max(glyph.height);
        }
        Self { glyphs, line_height }
    }

    #[must_use]
    pub fn from_glyphs(
        glyphs: impl IntoIterator<Item = (char, ScreenPicture)>,
    ) -> Self {
        let mut slots = [None; 128];
        let mut line_height = 8;
        for (character, picture) in glyphs {
            if let Some(slot) = slots.get_mut(character as usize) {
                *slot = Some(picture);
                line_height = line_height.max(picture.height);
            }
        }
        Self { glyphs: slots, line_height }
    }

    #[must_use]
    pub const fn line_height(&self) -> u16 {
        self.line_height
    }

    /// The height of a capital letter, which the menus' labels are set in.
    #[must_use]
    pub fn cap_height(&self) -> f32 {
        self.glyph('A').map_or(f32::from(self.line_height), |glyph| {
            f32::from(glyph.height)
        })
    }

    #[must_use]
    pub fn measure_width(&self, text: &str) -> f32 {
        let mut x = 0.0_f32;
        let mut widest = 0.0_f32;
        for character in text.chars() {
            match character {
                '\r' => {}
                '\n' => {
                    widest = widest.max(x);
                    x = 0.0;
                }
                _ => x += self.advance(character),
            }
        }
        widest.max(x)
    }

    /// Breaks `text` between words into lines at most `max_width` wide. A
    /// longer word keeps a line of its own, and empty lines stay.
    #[must_use]
    pub fn wrap(&self, text: &str, max_width: f32) -> Vec<String> {
        let mut wrapped = Vec::new();
        for paragraph in text.split('\n') {
            if paragraph.is_empty() {
                wrapped.push(String::new());
                continue;
            }
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty()
                    && self.measure_width(&candidate) > max_width
                {
                    wrapped.push(std::mem::take(&mut line));
                }
                if line.is_empty() {
                    line.push_str(word);
                } else {
                    line.push(' ');
                    line.push_str(word);
                }
            }
            if !line.is_empty() {
                wrapped.push(line);
            }
        }
        wrapped
    }

    /// Fits `text` into a box as large as it can: breaks it between words and
    /// shrinks it, to half its size at most. `row` is the height of a line
    /// at full size. What is still too much ends in `...`.
    #[must_use]
    pub fn fit(
        &self,
        text: &str,
        [width, height]: [f32; 2],
        row: f32,
    ) -> FittedText {
        let mut fitted = FittedText { lines: Vec::new(), size: 1.0 };
        for size in TEXT_SIZES {
            let lines: Vec<String> = text
                .split('\n')
                .flat_map(|line| {
                    if self.measure_width(line) * size <= width {
                        vec![line.to_owned()]
                    } else {
                        self.wrap(line, width / size)
                    }
                })
                .collect();
            let tall = lines.len() as f32 * row * size > height;
            let wide = lines
                .iter()
                .any(|line| self.measure_width(line) * size > width);
            fitted = FittedText { lines, size };
            if !tall && !wide {
                return fitted;
            }
        }
        let rows = (height / (row * fitted.size)).floor().max(1.0) as usize;
        if fitted.lines.len() > rows {
            fitted.lines.truncate(rows);
            if let Some(last) = fitted.lines.last_mut() {
                let room = width / fitted.size - self.measure_width("...");
                while self.measure_width(last) > room && last.pop().is_some() {}
                last.push_str("...");
            }
        }
        fitted
    }

    /// Fits `text` into a box without breaking its lines, by shrinking it to
    /// half its size at most. If that is not enough, lines that are too long
    /// break between words, and the text is taller than the box.
    #[must_use]
    pub fn fit_lines(
        &self,
        text: &str,
        [width, height]: [f32; 2],
        row: f32,
    ) -> FittedText {
        let lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        let widest = self.measure_width(text);
        let fits = |size: &f32| {
            widest * size <= width && lines.len() as f32 * row * size <= height
        };
        if let Some(size) = TEXT_SIZES.into_iter().find(fits) {
            return FittedText { lines, size };
        }
        let size = TEXT_SIZES.into_iter().fold(1.0, f32::min);
        let width = width / size;
        let lines = lines
            .into_iter()
            .flat_map(|line| {
                if self.measure_width(&line) <= width {
                    vec![line]
                } else {
                    self.wrap(&line, width)
                }
            })
            .collect();
        FittedText { lines, size }
    }

    fn advance(&self, character: char) -> f32 {
        match character {
            '\r' | '\n' => 0.0,
            '\t' => 16.0,
            ' ' => 4.0,
            _ => self
                .glyph(character)
                .map_or(4.0, |glyph| f32::from(glyph.width)),
        }
    }

    fn glyph(&self, character: char) -> Option<ScreenPicture> {
        let code = character.to_ascii_uppercase() as usize;
        self.glyphs.get(code).copied().flatten()
    }

    /// As [`Self::layout`], with everything scaled by `size`.
    pub(crate) fn layout_scaled(
        &self,
        text: &str,
        position: [f32; 2],
        size: f32,
    ) -> Vec<ScreenSprite> {
        let mut sprites = self.layout(text, [0.0, 0.0]);
        for sprite in &mut sprites {
            for (at, from) in sprite.position.iter_mut().zip(position) {
                *at = *at * size + from;
            }
            sprite.scale = sprite.scale.map(|scale| scale * size);
        }
        sprites
    }

    /// Lays out ASCII text as viewport-space sprites. Lowercase letters use
    /// Doom's uppercase glyphs; spaces, tabs and line breaks advance layout.
    #[must_use]
    pub fn layout(&self, text: &str, position: [f32; 2]) -> Vec<ScreenSprite> {
        let mut sprites = Vec::new();
        let mut x = position[0];
        let mut y = position[1];
        for character in text.chars() {
            match character {
                '\r' => continue,
                '\n' => {
                    x = position[0];
                    y += f32::from(self.line_height);
                    continue;
                }
                '\t' => {
                    x += 16.0;
                    continue;
                }
                ' ' => {
                    x += 4.0;
                    continue;
                }
                _ => {}
            }
            let Some(glyph) = self.glyph(character) else {
                x += self.advance(character);
                continue;
            };
            sprites.push(glyph.sprite_at([x, y], 1.0));
            x += self.advance(character);
        }
        sprites
    }
}
