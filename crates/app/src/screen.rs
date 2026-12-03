//! Named classic pictures drawn on the virtual screen.

use redlink_render::{RenderError, Renderer, ScreenImage};
use redlink_resources::{LumpName, Namespace, Palette, ResourceStore};
use tracing::warn;

use crate::startup::MaterialTexels;

/// An uploaded picture: its renderer image and classic draw offsets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ScreenPicture {
    pub(crate) image: u32,
    /// Subtracted from a draw position, as classic Doom places pictures.
    pub(crate) offset: [i16; 2],
}

/// Pictures decoded at load time, awaiting upload.
pub(crate) struct DecodedPictures {
    entries: Vec<(LumpName, MaterialTexels, [i16; 2])>,
}

impl DecodedPictures {
    /// Decodes the named pictures. A missing or malformed picture is
    /// reported and left out; whatever draws it is then not drawn.
    pub(crate) fn load(resources: &ResourceStore, names: &[LumpName]) -> Self {
        let entries = names
            .iter()
            .filter_map(|&name| {
                let Some(id) = resources.find(Namespace::Global, name) else {
                    warn!(picture = name.as_str(), "screen picture is missing");
                    return None;
                };
                match resources.decode_picture(id) {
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
        Self { entries }
    }

    /// Uploads the pictures and their palette to the renderer.
    pub(crate) fn upload(
        &self,
        renderer: &mut Renderer<'_>,
        palette: &Palette,
    ) -> Result<ScreenPictures, RenderError> {
        let images: Vec<_> = self
            .entries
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
        renderer.set_screen_images(&images, &colours)?;
        let pictures = self
            .entries
            .iter()
            .zip(0_u32..)
            .map(|((name, _, offset), image)| {
                (*name, ScreenPicture { image, offset: *offset })
            })
            .collect();
        Ok(ScreenPictures { pictures })
    }
}

/// Uploaded pictures by lump name.
#[derive(Debug, Default)]
pub(crate) struct ScreenPictures {
    pictures: Vec<(LumpName, ScreenPicture)>,
}

impl ScreenPictures {
    pub(crate) fn get(&self, name: LumpName) -> Option<ScreenPicture> {
        self.pictures
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, picture)| *picture)
    }
}
