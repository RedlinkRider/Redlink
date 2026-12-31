//! Named classic pictures drawn in screen UI space.

use std::collections::{BTreeMap, BTreeSet};

use redlink_render::{RenderError, Renderer, ScreenImage};
use redlink_resources::{
    IndexedImage, LumpName, Namespace, Palette, ResourceId, ResourceStore,
};
pub(crate) use redlink_ui::{ScreenFont, ScreenPicture, ScreenPictures};
use tracing::warn;

use redlink_render::MaterialTexels;

/// Decoded screen pictures with the palettes they are uploaded with.
pub(crate) struct ScreenArt {
    pub(crate) pictures: DecodedPictures,
    pub(crate) palette: Palette,
    pub(crate) lit_palette: Vec<u8>,
}

impl ScreenArt {
    /// Uploads the pictures; the same art always gets the same image indices.
    pub(crate) fn upload(
        &self,
        renderer: &mut Renderer<'_>,
    ) -> Result<ScreenPictures, RenderError> {
        self.pictures.upload(renderer, &self.palette, &self.lit_palette)
    }
}

/// Pictures decoded at load time, awaiting upload.
pub(crate) struct DecodedPictures {
    entries: Vec<DecodedPicture>,
    border_flat: Option<LumpName>,
}

struct DecodedPicture {
    name: LumpName,
    /// The palette translation whose colors it has.
    translation: Option<LumpName>,
    texels: MaterialTexels,
    /// The high-resolution picture to draw at the size of the ordinary one.
    detailed: Option<MaterialTexels>,
    offset: [i16; 2],
}

impl DecodedPicture {
    /// The picture `image` of the lump `id`, and what a WAD brings for it.
    fn new(
        resources: &ResourceStore,
        id: ResourceId,
        name: LumpName,
        image: &IndexedImage,
        palette: &Palette,
    ) -> Self {
        let detailed =
            resources.decode_high_resolution(name, id.mount(), palette);
        Self {
            name,
            translation: None,
            texels: MaterialTexels::from_image(image),
            detailed: detailed.as_ref().map(MaterialTexels::from_image),
            offset: [image.left_offset, image.top_offset],
        }
    }

    /// Its high-resolution picture if `detailed`, or else the ordinary one.
    fn shown(&self, detailed: bool) -> ScreenImage<'_> {
        let detailed = self.detailed.as_ref().filter(|_| detailed);
        let picture = detailed.unwrap_or(&self.texels);
        let [width, height] = picture.size();
        ScreenImage {
            width,
            height,
            texels: &picture.texels,
            colors: picture.colors.as_deref(),
            drawn_size: Some(self.texels.size()),
        }
    }
}

impl DecodedPictures {
    /// Decodes the named pictures, or flats when no picture has the name.
    /// A missing or malformed picture is reported and left out; whatever
    /// draws it is then not drawn.
    pub(crate) fn load(
        resources: &ResourceStore,
        names: &[LumpName],
        palette: &Palette,
    ) -> Self {
        let mut entries: Vec<_> = names
            .iter()
            .filter_map(|&name| {
                let (id, image) = decode_named(resources, name, palette)?;
                Some(DecodedPicture::new(resources, id, name, &image, palette))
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
                    entries.push(DecodedPicture::new(resources, id, name, &image, palette));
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

    /// Adds the pictures of `looks` in the colors of the palette translation
    /// that each has beside its name.
    pub(crate) fn add_translated(
        &mut self,
        resources: &ResourceStore,
        looks: &BTreeSet<[LumpName; 2]>,
        palette: &Palette,
    ) {
        let mut tables = BTreeMap::new();
        for &[name, translation] in looks {
            let table = tables
                .entry(translation)
                .or_insert_with(|| resources.palette_translation(translation));
            let Some(table) = table else { continue };
            let Some((id, image)) = decode_named(resources, name, palette)
            else {
                continue;
            };
            let detailed =
                resources.decode_high_resolution(name, id.mount(), palette);
            let texels =
                |image| MaterialTexels::from_image(&table.apply(image));
            self.entries.push(DecodedPicture {
                name,
                translation: Some(translation),
                offset: [image.left_offset, image.top_offset],
                texels: texels(image),
                detailed: detailed.map(texels),
            });
        }
    }

    /// Replaces the picture `name` by the flat of the same name, if there is
    /// one. A story's backdrop is a flat wherever it can be.
    pub(crate) fn prefer_flat(
        &mut self,
        resources: &ResourceStore,
        name: LumpName,
        palette: &Palette,
    ) {
        let flat = resources
            .find(Namespace::Flats, name)
            .and_then(|id| Some((id, resources.decode_flat(id).ok()?)));
        if let Some((id, image)) = flat {
            self.entries.retain(|entry| {
                entry.name != name || entry.translation.is_some()
            });
            self.entries.push(DecodedPicture::new(
                resources, id, name, &image, palette,
            ));
        }
    }

    /// Uploads the pictures, their palette and the lit palette rows that
    /// light the weapon.
    pub(crate) fn upload(
        &self,
        renderer: &mut Renderer<'_>,
        palette: &Palette,
        lit_palette: &[u8],
    ) -> Result<ScreenPictures, RenderError> {
        let maximum = renderer.max_texture_dimension_2d();
        let pixel_budget = u64::from(maximum) * u64::from(maximum);
        let mut used_pixels = 0_u64;
        let mut entries = Vec::with_capacity(self.entries.len());
        for entry @ DecodedPicture { name, texels, .. } in &self.entries {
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
        let colours: Vec<u8> = (0..=u8::MAX)
            .flat_map(|index| {
                let [red, green, blue] = palette.color(index);
                [red, green, blue, 255]
            })
            .chain(lit_palette.iter().copied())
            .collect();
        let mut send = |detailed| {
            let images: Vec<_> =
                entries.iter().map(|entry| entry.shown(detailed)).collect();
            renderer.set_screen_images(&images, &colours)
        };
        let mut sent = send(true);
        if matches!(sent, Err(RenderError::ScreenAtlasTooLarge))
            && entries.iter().any(|entry| entry.detailed.is_some())
        {
            warn!(
                "high-resolution screen pictures do not fit the graphics card; using the ordinary ones"
            );
            sent = send(false);
        }
        if let Err(error) = sent {
            if matches!(error, RenderError::ScreenAtlasTooLarge) {
                warn!(
                    "screen pictures do not fit the GPU atlas; continuing without screen artwork"
                );
                return Ok(ScreenPictures::default());
            }
            return Err(error);
        }
        let (mut pictures, mut translated) = (Vec::new(), Vec::new());
        for (entry, image) in entries.into_iter().zip(0_u32..) {
            let picture = ScreenPicture {
                image,
                width: entry.texels.width,
                height: entry.texels.height,
                offset: entry.offset,
            };
            match entry.translation {
                None => pictures.push((entry.name, picture)),
                Some(table) => translated.push(([entry.name, table], picture)),
            }
        }
        let border_fill = self.border_flat.and_then(|name| {
            pictures
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .map(|(_, picture)| picture.image)
        });
        Ok(ScreenPictures::new(pictures, border_fill)
            .with_translated(translated))
    }
}

/// Finds and decodes the picture or flat `name`. `None`, with a warning in
/// the log, if it is missing or malformed.
fn decode_named(
    resources: &ResourceStore,
    name: LumpName,
    palette: &Palette,
) -> Option<(ResourceId, IndexedImage)> {
    let id = resources
        .find(Namespace::Global, name)
        .or_else(|| resources.find(Namespace::Sprites, name))
        .or_else(|| resources.find(Namespace::Patches, name));
    let flat = id.is_none();
    let Some(id) = id.or_else(|| resources.find(Namespace::Flats, name)) else {
        warn!(picture = name.as_str(), "screen picture is missing");
        return None;
    };
    let decoded = if flat {
        resources.decode_flat(id)
    } else {
        resources.decode_picture_with_palette(id, palette)
    };
    match decoded {
        Ok(image) => Some((id, image)),
        Err(error) => {
            warn!(%error, "screen picture could not be decoded");
            None
        }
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

#[cfg(test)]
pub(crate) mod recording;

#[cfg(test)]
mod tests {
    use super::{ScreenFont, ScreenPicture, ScreenPictures};
    use crate::ui::ScreenUi;
    use redlink_render::{ScreenShade, ScreenSprite};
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
                    scale: [1.0, 1.0],
                    shade: ScreenShade::Plain,
                    framed: false,
                    part: None,
                },
                ScreenSprite {
                    image: 7,
                    position: [15.0, 20.0],
                    scale: [1.0, 1.0],
                    shade: ScreenShade::Plain,
                    framed: false,
                    part: None,
                },
                ScreenSprite {
                    image: 3,
                    position: [9.0, 26.0],
                    scale: [1.0, 1.0],
                    shade: ScreenShade::Plain,
                    framed: false,
                    part: None,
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
                scale: [1.0, 1.0],
                shade: ScreenShade::Plain,
                framed: false,
                part: None,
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
                    scale: [1.0, 1.0],
                    shade: ScreenShade::Plain,
                    framed: false,
                    part: None,
                },
                ScreenSprite {
                    image: 7,
                    position: [25.0, 10.0],
                    scale: [1.0, 1.0],
                    shade: ScreenShade::Plain,
                    framed: false,
                    part: None,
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
                scale: [1.0, 1.0],
                shade: ScreenShade::Plain,
                framed: false,
                part: None,
            }]
        );
    }

    fn font() -> ScreenFont {
        let name = |name| LumpName::parse(name).unwrap();
        let pictures = ScreenPictures::new(
            vec![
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
            None,
        );
        pictures.font()
    }
}
