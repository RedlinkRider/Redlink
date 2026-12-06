//! Named classic pictures drawn in screen UI space.

use redlink_render::{RenderError, Renderer, ScreenImage, ScreenSprite};
use redlink_resources::{LumpName, Namespace, Palette, ResourceStore};
use tracing::warn;

use crate::startup::MaterialTexels;

/// An uploaded picture: its renderer image and classic draw offsets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ScreenPicture {
    pub(crate) image: u32,
    pub(crate) width: u16,
    pub(crate) height: u16,
    /// Subtracted from a draw position, as classic Doom places pictures.
    pub(crate) offset: [i16; 2],
}

/// Pictures decoded at load time, awaiting upload.
pub(crate) struct DecodedPictures {
    entries: Vec<(LumpName, MaterialTexels, [i16; 2])>,
    border_flat: Option<LumpName>,
}

impl DecodedPictures {
    /// Decodes the named pictures. A missing or malformed picture is
    /// reported and left out; whatever draws it is then not drawn.
    pub(crate) fn load(
        resources: &ResourceStore,
        names: &[LumpName],
        palette: &Palette,
    ) -> Self {
        let mut entries: Vec<_> = names
            .iter()
            .filter_map(|&name| {
                let id = resources
                    .find(Namespace::Global, name)
                    .or_else(|| resources.find(Namespace::Sprites, name));
                let Some(id) = id else {
                    warn!(picture = name.as_str(), "screen picture is missing");
                    return None;
                };
                match resources.decode_picture_with_palette(id, palette) {
                    Ok(image) => Some((
                        name,
                        MaterialTexels::from_image(&image),
                        [image.left_offset, image.top_offset],
                    )),
                    Err(error) => {
                        warn!(%error, "screen picture could not be decoded");
                        None
                    }
                }
            })
            .collect();
        let commercial = LumpName::parse("MAP01")
            .ok()
            .is_some_and(|name| resources.base_iwad_has_map(name));
        let candidates = if commercial {
            ["GRNROCK", "FLOOR7_2"]
        } else {
            ["FLOOR7_2", "GRNROCK"]
        };
        let border_flat = candidates.into_iter().find_map(|candidate| {
            let name = LumpName::parse(candidate).ok()?;
            if !resources.base_iwad_has_lump(Namespace::Flats, name) {
                return None;
            }
            let id = resources.find(Namespace::Flats, name)?;
            match resources.decode_flat(id) {
                Ok(image) => {
                    entries.push((name, MaterialTexels::from_image(&image), [0, 0]));
                    Some(name)
                }
                Err(error) => {
                    warn!(%error, flat = name.as_str(), "view-border flat could not be decoded");
                    None
                }
            }
        });
        if border_flat.is_none() {
            warn!("base IWAD has no supported view-border flat");
        }
        Self { entries, border_flat }
    }

    /// Uploads the pictures and their palette to the renderer.
    pub(crate) fn upload(
        &self,
        renderer: &mut Renderer<'_>,
        palette: &Palette,
    ) -> Result<ScreenPictures, RenderError> {
        let maximum = renderer.max_texture_dimension_2d();
        let pixel_budget = u64::from(maximum) * u64::from(maximum);
        let mut used_pixels = 0_u64;
        let mut entries = Vec::with_capacity(self.entries.len());
        for entry @ (name, texels, _) in &self.entries {
            let width = u32::from(texels.width);
            let height = u32::from(texels.height);
            let pixels = u64::from(width) * u64::from(height);
            if width > maximum
                || height > maximum
                || used_pixels.saturating_add(pixels) > pixel_budget
            {
                warn!(
                    picture = name.as_str(),
                    width,
                    height,
                    maximum,
                    "screen picture exceeds the device atlas budget; omitting it"
                );
                continue;
            }
            used_pixels += pixels;
            entries.push(entry);
        }
        let images: Vec<_> = entries
            .iter()
            .map(|(_, texels, _)| ScreenImage {
                width: u32::from(texels.width),
                height: u32::from(texels.height),
                texels: &texels.texels,
            })
            .collect();
        let colours: Vec<u8> = (0..=u8::MAX)
            .flat_map(|index| {
                let [red, green, blue] = palette.color(index);
                [red, green, blue, 255]
            })
            .collect();
        if let Err(error) = renderer.set_screen_images(&images, &colours) {
            if matches!(error, RenderError::ScreenAtlasTooLarge) {
                warn!(
                    "screen pictures do not fit the GPU atlas; continuing without screen artwork"
                );
                return Ok(ScreenPictures::default());
            }
            return Err(error);
        }
        let pictures: Vec<_> = entries
            .into_iter()
            .zip(0_u32..)
            .map(|((name, texels, offset), image)| {
                (
                    *name,
                    ScreenPicture {
                        image,
                        width: texels.width,
                        height: texels.height,
                        offset: *offset,
                    },
                )
            })
            .collect();
        let border_fill = self.border_flat.and_then(|name| {
            pictures
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .map(|(_, picture)| picture.image)
        });
        Ok(ScreenPictures { pictures, border_fill })
    }
}

/// Uploaded pictures by lump name.
#[derive(Clone, Debug, Default)]
pub(crate) struct ScreenPictures {
    pictures: Vec<(LumpName, ScreenPicture)>,
    border_fill: Option<u32>,
}

impl ScreenPictures {
    pub(crate) const fn border_fill(&self) -> Option<u32> {
        self.border_fill
    }

    pub(crate) fn get(&self, name: LumpName) -> Option<ScreenPicture> {
        self.pictures
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, picture)| *picture)
    }

    /// Builds a layout font from the available classic Doom glyph pictures.
    pub(crate) fn font(&self) -> ScreenFont {
        ScreenFont::from_pictures(self)
    }
}

/// Available printable classic Doom `STCFN` glyphs from the mounted WADs.
pub(crate) fn font_glyph_names(resources: &ResourceStore) -> Vec<LumpName> {
    (b'!'..=b'~')
        .filter_map(|character| {
            let name = LumpName::parse(&format!("STCFN{character:03}")).ok()?;
            resources.find(Namespace::Global, name).map(|_| name)
        })
        .collect()
}

/// Layout for classic Doom's variable-width bitmap font.
#[derive(Clone, Debug)]
pub(crate) struct ScreenFont {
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

    pub(crate) fn from_glyphs(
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

    pub(crate) const fn line_height(&self) -> u16 {
        self.line_height
    }

    pub(crate) fn measure_width(&self, text: &str) -> f32 {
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
    pub(crate) fn layout(
        &self,
        text: &str,
        position: [f32; 2],
    ) -> Vec<ScreenSprite> {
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
            });
            x += self.advance(character);
        }
        sprites
    }
}

#[cfg(test)]
mod tests {
    use super::{ScreenFont, ScreenPicture, ScreenPictures};
    use crate::ui::ScreenUi;
    use redlink_render::ScreenSprite;
    use redlink_resources::LumpName;

    #[test]
    fn doom_font_layout_uses_width_offsets_case_and_line_breaks() {
        let font = font();

        assert_eq!(
            font.layout("De\nd", [10.0, 20.0]),
            [
                ScreenSprite {
                    image: 3,
                    position: [9.0, 18.0],
                    scale: [1.0, 1.0]
                },
                ScreenSprite {
                    image: 7,
                    position: [15.0, 20.0],
                    scale: [1.0, 1.0]
                },
                ScreenSprite {
                    image: 3,
                    position: [9.0, 26.0],
                    scale: [1.0, 1.0]
                },
            ]
        );
    }

    #[test]
    fn text_overlays_can_update_move_hide_show_and_remove() {
        let mut layer = ScreenUi::new(font());
        let id = layer.add("D", [10.0, 20.0]);
        let mut sprites = Vec::new();
        layer.append_sprites(&mut sprites);
        assert_eq!(sprites.len(), 1);

        assert!(layer.set_visible(id, false));
        sprites.clear();
        layer.append_sprites(&mut sprites);
        assert!(sprites.is_empty());

        assert!(layer.set_text(id, "e"));
        assert!(layer.set_position(id, [4.0, 5.0]));
        assert!(layer.set_visible(id, true));
        layer.append_sprites(&mut sprites);
        assert_eq!(
            sprites,
            [ScreenSprite {
                image: 7,
                position: [3.0, 5.0],
                scale: [1.0, 1.0]
            }]
        );

        assert!(layer.remove(id));
        assert!(!layer.remove(id));
        sprites.clear();
        layer.append_sprites(&mut sprites);
        assert!(sprites.is_empty());
        assert!(!layer.set_text(id, "D"));
    }

    #[test]
    fn right_aligned_overlay_keeps_its_edge_when_text_changes() {
        let mut layer = ScreenUi::new(font());
        let id = layer.add_right_aligned("De", [30.0, 10.0]);
        let mut sprites = Vec::new();
        layer.append_sprites(&mut sprites);
        assert_eq!(
            sprites,
            [
                ScreenSprite {
                    image: 3,
                    position: [19.0, 8.0],
                    scale: [1.0, 1.0]
                },
                ScreenSprite {
                    image: 7,
                    position: [25.0, 10.0],
                    scale: [1.0, 1.0]
                },
            ]
        );

        assert!(layer.set_text(id, "D"));
        sprites.clear();
        layer.append_sprites(&mut sprites);
        assert_eq!(
            sprites,
            [ScreenSprite {
                image: 3,
                position: [23.0, 8.0],
                scale: [1.0, 1.0]
            }]
        );
    }

    fn font() -> ScreenFont {
        let name = |name| LumpName::parse(name).unwrap();
        let pictures = ScreenPictures {
            pictures: vec![
                (
                    name("STCFN068"),
                    ScreenPicture {
                        image: 3,
                        width: 6,
                        height: 8,
                        offset: [1, 2],
                    },
                ),
                (
                    name("STCFN069"),
                    ScreenPicture {
                        image: 7,
                        width: 4,
                        height: 7,
                        offset: [1, 0],
                    },
                ),
            ],
            border_fill: None,
        };
        ScreenFont::from_pictures(&pictures)
    }
}
