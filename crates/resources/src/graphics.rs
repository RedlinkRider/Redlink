use crustywad::ParseOptions;
use std::collections::HashMap;

use crustywad::gfx::{Colormap, Flat, Playpal};

use crate::{LumpName, Namespace, ResourceError, ResourceId, ResourceStore};

mod picture;
mod walls;

pub use walls::WallTextureCatalog;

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

/// Palette-index remapping tables decoded from a Doom `COLORMAP` lump.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColormapSet {
    maps: Vec<[u8; 256]>,
}

impl ColormapSet {
    /// Returns the tables in source order, at least 32 of them.
    ///
    /// Classic lumps hold 34: light levels from brightest (0) to darkest
    /// (31), the invulnerability map and an all-black map. Each table maps
    /// a palette index to the index drawn in its place.
    #[must_use]
    pub fn maps(&self) -> &[[u8; 256]] {
        &self.maps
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

/// Mount-aware collection of decoded classic Doom flats.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FlatCatalog {
    flats: HashMap<LumpName, IndexedImage>,
    /// Names in mount and directory order of the lumps that define them.
    order: Vec<LumpName>,
    /// Classic flat number of each flat: the lumps between its mount's
    /// `F_START` and the flat, nested markers included. A flat of a mount
    /// without `F_START` gets its position in `order` instead.
    numbers: HashMap<LumpName, usize>,
}

impl FlatCatalog {
    #[must_use]
    pub fn get(&self, name: LumpName) -> Option<&IndexedImage> {
        self.flats.get(&name)
    }

    /// Flats from `first` to `last` inclusive in directory order, with the
    /// classic flat number of `first`: the count of lumps between its
    /// mount's `F_START` and it, nested markers included. A mount that
    /// marks its flats only with `FF_START`, which the original cannot
    /// load, has no such count; its flats report their position among all
    /// flats, which shifts only the frame an animation starts on. Classic
    /// animations name such a range by its ends. `None` when either is
    /// absent or `last` precedes `first`.
    #[must_use]
    pub fn sequence(
        &self,
        first: LumpName,
        last: LumpName,
    ) -> Option<(usize, &[LumpName])> {
        let (_, names) = sequence(&self.order, first, last)?;
        Some((*self.numbers.get(&first)?, names))
    }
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

impl ResourceStore {
    /// Strictly decodes all resolved entries in the flat namespace.
    pub fn decode_flats(&self) -> Result<FlatCatalog, ResourceError> {
        let mut flats = HashMap::new();
        let mut names = HashMap::new();
        for (name, id) in self.resolved_in_namespace(Namespace::Flats) {
            if self.info(id).is_none_or(|info| info.length != 64 * 64) {
                continue;
            }
            flats.insert(name, self.decode_flat(id)?);
            names.insert(id, name);
        }
        let mut order = Vec::new();
        let mut numbers = HashMap::new();
        for mount in self.mount_ids() {
            let Some(entries) = self.mount_entries(mount) else { continue };
            // Lumps seen since this mount's `F_START`, once it was seen.
            let mut since_start = None;
            for id in entries {
                let starts_flats = self
                    .info(id)
                    .is_some_and(|info| info.name.as_str() == "F_START");
                if starts_flats {
                    since_start = Some(0_usize);
                    continue;
                }
                if let Some(name) = names.get(&id) {
                    numbers.insert(*name, since_start.unwrap_or(order.len()));
                    order.push(*name);
                }
                if let Some(count) = since_start.as_mut() {
                    *count += 1;
                }
            }
        }
        Ok(FlatCatalog { flats, order, numbers })
    }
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

    /// Strictly decodes a `COLORMAP` entry without exposing parser types.
    pub fn decode_colormaps(
        &self,
        id: ResourceId,
    ) -> Result<ColormapSet, ResourceError> {
        let bytes = self.bytes(id)?;
        let colormap = Colormap::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "COLORMAP", error))?;
        Ok(ColormapSet { maps: colormap.tables().to_vec() })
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

/// Generates an opaque checkerboard that makes an undecodable picture visible
/// without leaving holes in the map.
fn diagnostic_picture(
    width: u16,
    height: u16,
    colors: (u8, u8),
) -> IndexedImage {
    let (width, height) =
        if checked_picture_dimensions(width, height, 1 << 24).is_some() {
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
    }
}

fn diagnostic_palette_colors(palette: Option<&Palette>) -> (u8, u8) {
    palette.map_or((0, u8::MAX), |palette| {
        (
            nearest_palette_index(palette, [0, 0, 0]),
            nearest_palette_index(palette, [255, 0, 255]),
        )
    })
}

fn nearest_palette_index(palette: &Palette, color: [u8; 3]) -> u8 {
    let mut closest = (u32::MAX, 0_u8);
    for (index, candidate) in palette.colors.iter().enumerate() {
        let distance = color
            .iter()
            .zip(candidate)
            .map(|(channel, target)| {
                let delta = i32::from(*channel) - i32::from(*target);
                (delta * delta) as u32
            })
            .sum();
        if distance < closest.0 {
            closest = (distance, u8::try_from(index).unwrap_or(0));
        }
    }
    closest.1
}

fn picture_dimensions(bytes: &[u8]) -> Option<(u16, u16)> {
    let (width, height) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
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
    checked_picture_dimensions(width, height, 1 << 24)
}

fn checked_picture_dimensions(
    width: u16,
    height: u16,
    max_pixels: usize,
) -> Option<(u16, u16)> {
    usize::from(width)
        .checked_mul(usize::from(height))
        .filter(|count| width > 0 && height > 0 && *count <= max_pixels)
        .map(|_| (width, height))
}

/// Validates a texture definition and gives every patch it places a slot
/// in `ids`, unless `slots` already maps that patch to one.
pub(super) fn coverage_bytes(mask: &[bool]) -> Vec<u8> {
    mask.iter().map(|covered| u8::from(*covered) * 255).collect()
}
