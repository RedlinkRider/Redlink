use crustywad::ParseOptions;
use crustywad::gfx::{Flat, Picture, Playpal};

use crate::{ResourceError, ResourceId, ResourceStore};

/// One 256-color RGB palette decoded from a Doom `PLAYPAL` lump.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Palette {
    colors: [[u8; 3]; 256],
}

impl Palette {
    /// Returns the RGB color assigned to a palette index.
    #[must_use]
    #[allow(
        clippy::indexing_slicing,
        reason = "every u8 value is a valid index into a 256-entry palette"
    )]
    pub fn color(&self, index: u8) -> [u8; 3] {
        self.colors[usize::from(index)]
    }
}

/// Every palette contained in a Doom `PLAYPAL` lump, in source order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaletteSet {
    palettes: Vec<Palette>,
}

impl PaletteSet {
    /// Returns the decoded palettes in source order.
    #[must_use]
    pub fn palettes(&self) -> &[Palette] {
        &self.palettes
    }
}

/// Renderer-neutral, row-major indexed pixels and their coverage.
///
/// A covered pixel contains an index into a [`Palette`]. An uncovered pixel
/// is transparent; its stored index has no meaning.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexedImage {
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
    /// Horizontal draw offset used by Doom pictures and sprites.
    pub left_offset: i16,
    /// Vertical draw offset used by Doom pictures and sprites.
    pub top_offset: i16,
    /// Row-major palette indices.
    pub pixels: Vec<u8>,
    /// Row-major coverage bytes: 255 is opaque and 0 is transparent.
    pub coverage: Vec<u8>,
}

impl IndexedImage {
    /// Expands this indexed image into row-major RGBA8 pixels.
    #[must_use]
    pub fn to_rgba(&self, palette: &Palette) -> RgbaImage {
        let mut pixels =
            Vec::with_capacity(self.pixels.len().saturating_mul(4));
        for (index, coverage) in self.pixels.iter().zip(&self.coverage) {
            if *coverage != 0 {
                let [red, green, blue] = palette.color(*index);
                pixels.extend_from_slice(&[red, green, blue, 255]);
            } else {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
        RgbaImage { width: self.width, height: self.height, pixels }
    }
}

/// Renderer-neutral, row-major RGBA8 pixels suitable for a future GPU upload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RgbaImage {
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
    /// Four bytes per pixel in red, green, blue, alpha order.
    pub pixels: Vec<u8>,
}

impl ResourceStore {
    /// Strictly decodes a `PLAYPAL` entry without exposing parser types.
    pub fn decode_palette_set(
        &self,
        id: ResourceId,
    ) -> Result<PaletteSet, ResourceError> {
        let bytes = self.bytes(id)?;
        let playpal = Playpal::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "PLAYPAL", error))?;
        let palettes = playpal
            .palettes()
            .iter()
            .map(|palette| Palette {
                colors: std::array::from_fn(|index| palette.rgb(index as u8)),
            })
            .collect();
        Ok(PaletteSet { palettes })
    }

    /// Strictly decodes a classic Doom picture or sprite entry.
    pub fn decode_picture(
        &self,
        id: ResourceId,
    ) -> Result<IndexedImage, ResourceError> {
        let bytes = self.bytes(id)?;
        let picture = Picture::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "picture", error))?;
        let image = picture.to_indexed();
        Ok(IndexedImage {
            width: image.width,
            height: image.height,
            left_offset: picture.left_offset,
            top_offset: picture.top_offset,
            pixels: image.pixels,
            coverage: coverage_bytes(&image.mask),
        })
    }

    /// Strictly decodes a classic 64×64 Doom flat entry.
    pub fn decode_flat(
        &self,
        id: ResourceId,
    ) -> Result<IndexedImage, ResourceError> {
        let bytes = self.bytes(id)?;
        let flat = Flat::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "flat", error))?;
        let image = flat.to_indexed();
        Ok(IndexedImage {
            width: image.width,
            height: image.height,
            left_offset: 0,
            top_offset: 0,
            pixels: image.pixels,
            coverage: coverage_bytes(&image.mask),
        })
    }
}

fn coverage_bytes(mask: &[bool]) -> Vec<u8> {
    mask.iter().map(|covered| u8::from(*covered) * 255).collect()
}
