//! Decodes pictures, palettes, flats, sprites and wall textures into palette
//! indices.

use crate::{LumpName, png};

mod flats;
mod high_resolution;
mod mixing;
mod named_colormaps;
mod palette;
mod picture;
mod sprites;
mod walls;

pub use flats::FlatCatalog;
pub use mixing::Translucency;
pub use palette::{ColormapSet, Palette, PaletteSet};
pub use sprites::SpriteRotation;
pub(crate) use sprites::SpriteRotations;
pub use walls::WallTextureCatalog;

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
    /// Row-major RGB colors and a fourth byte, for a picture with colors
    /// that its palette lacks. The pixel has that color where the fourth
    /// byte is 255, and that of its index where it is 0. `pixels` holds the
    /// closest index even so.
    pub colors: Option<Vec<[u8; 4]>>,
}

fn sequence(
    order: &[LumpName],
    first: LumpName,
    last: LumpName,
) -> Option<(usize, &[LumpName])> {
    let start = order.iter().position(|name| *name == first)?;
    let end = order.iter().position(|name| *name == last)?;
    if end < start {
        return None;
    }
    Some((start, order.get(start..=end)?))
}

/// Generates an opaque checkerboard that makes an undecodable picture visible
/// without leaving holes in the map.
fn diagnostic_picture(
    width: u16,
    height: u16,
    colors: (u8, u8),
) -> IndexedImage {
    let (width, height) = if checked_picture_dimensions(width, height).is_some()
    {
        (width, height)
    } else {
        (64, 64)
    };
    let pixel_count = usize::from(width) * usize::from(height);
    let (dark, bright) = colors;
    let mut pixels = vec![dark; pixel_count];
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let x = index % usize::from(width);
        let y = index / usize::from(width);
        if (x / 8 + y / 8) % 2 == 0 {
            *pixel = bright;
        }
    }
    IndexedImage {
        width,
        height,
        left_offset: 0,
        top_offset: 0,
        pixels,
        coverage: vec![u8::MAX; pixel_count],
        colors: None,
    }
}

fn diagnostic_palette_colors(palette: Option<&Palette>) -> (u8, u8) {
    palette.map_or((0, u8::MAX), |palette| {
        (palette.nearest([0, 0, 0]), palette.nearest([255, 0, 255]))
    })
}

fn picture_dimensions(bytes: &[u8]) -> Option<(u16, u16)> {
    let (width, height) = if png::is_png(bytes) {
        if bytes.get(12..16)? != b"IHDR" {
            return None;
        }
        let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
        let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
        (u16::try_from(width).ok()?, u16::try_from(height).ok()?)
    } else {
        let width = u16::from_le_bytes(bytes.get(0..2)?.try_into().ok()?);
        let height = u16::from_le_bytes(bytes.get(2..4)?.try_into().ok()?);
        (width, height)
    };
    checked_picture_dimensions(width, height)
}

fn checked_picture_dimensions(width: u16, height: u16) -> Option<(u16, u16)> {
    usize::from(width)
        .checked_mul(usize::from(height))
        .filter(|count| width > 0 && height > 0 && *count <= png::MAX_PIXELS)
        .map(|_| (width, height))
}

pub(super) fn coverage_bytes(mask: &[bool]) -> Vec<u8> {
    mask.iter().map(|covered| u8::from(*covered) * 255).collect()
}
