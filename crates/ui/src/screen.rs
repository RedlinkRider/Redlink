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

/// Available uploaded screen pictures from mounted game resources.
#[derive(Clone, Debug, Default)]
pub struct ScreenPictures {
    pictures: Vec<(LumpName, ScreenPicture)>,
    border_fill: Option<u32>,
    border_picture: Option<ScreenPicture>,
}

impl ScreenPictures {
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
        Self { pictures, border_fill, border_picture }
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
        self.pictures
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, picture)| *picture)
    }

    /// Builds a layout font from the available classic Doom glyph pictures.
    #[must_use]
    pub fn font(&self) -> ScreenFont {
        ScreenFont::from_pictures(self)
    }
}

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
            sprites.push(ScreenSprite {
                image: glyph.image,
                position: [
                    x - f32::from(glyph.offset[0]),
                    y - f32::from(glyph.offset[1]),
                ],
                scale: [1.0, 1.0],
                shade: ScreenShade::Plain,
                framed: false,
            });
            x += self.advance(character);
        }
        sprites
    }
}
