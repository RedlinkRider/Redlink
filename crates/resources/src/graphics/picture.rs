//! Decodes Doom pictures, including tall ones, and PNG pictures.

use crustywad::ParseOptions;
use crustywad::gfx::Picture;
use std::collections::HashSet;
#[cfg(not(target_arch = "wasm32"))]
use std::panic::resume_unwind;

use super::{
    IndexedImage, Palette, checked_picture_dimensions, coverage_bytes,
};
use crate::{ResourceError, ResourceId, ResourceStore, png};

impl ResourceStore {
    /// Strictly decodes a classic Doom picture or sprite entry.
    ///
    /// PNG pictures require [`Self::decode_picture_with_palette`].
    /// See the [example](crate::PaletteSet).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::GraphicsDecode`] for a malformed picture
    /// and for any PNG.
    pub fn decode_picture(
        &self,
        id: ResourceId,
    ) -> Result<IndexedImage, ResourceError> {
        self.decode_picture_with_optional_palette(id, None)
    }

    /// Decodes a picture or sprite, using `palette` to index PNG resources.
    /// Classic Doom patch data already contains palette indices and ignores
    /// this argument. See the [example](crate::PaletteSet).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::GraphicsDecode`] for a malformed picture.
    pub fn decode_picture_with_palette(
        &self,
        id: ResourceId,
        palette: &Palette,
    ) -> Result<IndexedImage, ResourceError> {
        self.decode_picture_with_optional_palette(id, Some(palette))
    }

    fn decode_picture_with_optional_palette(
        &self,
        id: ResourceId,
        palette: Option<&Palette>,
    ) -> Result<IndexedImage, ResourceError> {
        let bytes = self.bytes(id)?;
        if png::is_png(bytes) {
            let palette = palette.ok_or_else(|| {
                self.graphics_error(
                    id,
                    "picture",
                    "PNG picture requires an explicit palette",
                )
            })?;
            return decode_png_picture(bytes, palette)
                .map_err(|error| self.graphics_error(id, "picture", error));
        }

        let picture = match Picture::parse(bytes, &ParseOptions::default()) {
            Ok(picture) => picture,
            Err(crustywad::gfx::GfxError::ExcessivePostData { .. }) => {
                return decode_shared_picture(bytes).map_err(|error| {
                    self.graphics_error(id, "picture", error)
                });
            }
            Err(error) => return Err(self.graphics_error(id, "picture", error)),
        };
        if picture.height <= u16::from(u8::MAX) {
            let image = picture.to_indexed();
            return Ok(IndexedImage {
                width: image.width,
                height: image.height,
                left_offset: picture.left_offset,
                top_offset: picture.top_offset,
                pixels: image.pixels,
                coverage: coverage_bytes(&image.mask),
                colors: None,
            });
        }

        decode_shared_picture(bytes)
            .map_err(|error| self.graphics_error(id, "picture", error))
    }
}

/// Finds the closest color of the palette for every pixel, and keeps the
/// pixels' own colors unless the palette has all of them.
fn decode_png_picture(
    bytes: &[u8],
    palette: &Palette,
) -> Result<IndexedImage, String> {
    let image = png::decode(bytes)?;
    let pixel_count = usize::from(image.width)
        .checked_mul(usize::from(image.height))
        .ok_or_else(|| "PNG pixel count overflowed".to_owned())?;
    let lookup = palette_lookup(palette);
    let mut pixels = Vec::with_capacity(pixel_count);
    let mut coverage = Vec::with_capacity(pixel_count);
    let (rgba_pixels, remainder) = image.pixels.as_chunks::<4>();
    if !remainder.is_empty() || rgba_pixels.len() != pixel_count {
        return Err("PNG RGBA pixel data is truncated".to_owned());
    }
    for &[red, green, blue, alpha] in rgba_pixels {
        let index = color_cube_index([red, green, blue]);
        pixels.push(lookup.get(index).copied().unwrap_or(0));
        coverage.push(alpha);
    }
    let of_palette: HashSet<_> =
        (0..=u8::MAX).map(|index| palette.color(index)).collect();
    let foreign = rgba_pixels.iter().any(|&[red, green, blue, alpha]| {
        alpha != 0 && !of_palette.contains(&[red, green, blue])
    });
    let colors = foreign.then(|| {
        let opaque = |&[red, green, blue, _]: &[u8; 4]| [red, green, blue, 255];
        rgba_pixels.iter().map(opaque).collect()
    });
    let [left_offset, top_offset] = png::offsets(bytes).unwrap_or_default();
    Ok(IndexedImage {
        width: image.width,
        height: image.height,
        left_offset,
        top_offset,
        pixels,
        coverage,
        colors,
    })
}

/// Builds a bounded 5-bit-per-channel nearest-color lookup for PLAYPAL.
fn palette_lookup(palette: &Palette) -> Vec<u8> {
    let mut lookup = vec![0; 32 * 32 * 32];
    for red in 0..32_u8 {
        for green in 0..32_u8 {
            for blue in 0..32_u8 {
                let color = [red * 8 + 4, green * 8 + 4, blue * 8 + 4];
                let index = usize::from(red) * 1024
                    + usize::from(green) * 32
                    + usize::from(blue);
                if let Some(slot) = lookup.get_mut(index) {
                    *slot = palette.nearest(color);
                }
            }
        }
    }
    lookup
}

fn color_cube_index([red, green, blue]: [u8; 3]) -> usize {
    usize::from(red >> 3) * 1024
        + usize::from(green >> 3) * 32
        + usize::from(blue >> 3)
}

/// Decodes pictures in order; native targets use available cores for
/// parallel decoding. Per-picture errors are retained for diagnostic fallback.
#[cfg(target_arch = "wasm32")]
pub(super) fn decode_pictures(
    store: &ResourceStore,
    ids: &[ResourceId],
    palette: Option<&Palette>,
) -> Vec<Result<IndexedImage, ResourceError>> {
    ids.iter()
        .map(|id| store.decode_picture_with_optional_palette(*id, palette))
        .collect()
}

/// Decodes pictures in parallel on native targets, preserving source order.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn decode_pictures(
    store: &ResourceStore,
    ids: &[ResourceId],
    palette: Option<&Palette>,
) -> Vec<Result<IndexedImage, ResourceError>> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let chunk = ids.len().div_ceil(threads).max(1);
    let decoded: Vec<Vec<_>> = std::thread::scope(|scope| {
        let workers: Vec<_> = ids
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|id| {
                            store.decode_picture_with_optional_palette(
                                *id, palette,
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| {
                worker.join().unwrap_or_else(|panic| resume_unwind(panic))
            })
            .collect()
    });
    decoded.into_iter().flatten().collect()
}

/// Decode columns independently. Column offsets may alias the same post chain.
fn decode_shared_picture(bytes: &[u8]) -> Result<IndexedImage, String> {
    let header = bytes.first_chunk::<8>().ok_or("truncated picture header")?;
    let width = u16::from_le_bytes([header[0], header[1]]);
    let height = u16::from_le_bytes([header[2], header[3]]);
    checked_picture_dimensions(width, height)
        .ok_or("invalid picture dimensions")?;
    let pixel_count = usize::from(width) * usize::from(height);
    let mut image = IndexedImage {
        width,
        height,
        left_offset: i16::from_le_bytes([header[4], header[5]]),
        top_offset: i16::from_le_bytes([header[6], header[7]]),
        pixels: vec![0; pixel_count],
        coverage: vec![0; pixel_count],
        colors: None,
    };
    let mut decoded = std::collections::HashMap::new();
    for column in 0..usize::from(width) {
        let offset = column_offset(bytes, column)?;
        if let Some(&first) = decoded.get(&offset) {
            for row in 0..usize::from(height) {
                let start = row * usize::from(width);
                for plane in [&mut image.pixels, &mut image.coverage] {
                    let value = *plane
                        .get(start + first)
                        .ok_or("missing source pixel")?;
                    *plane
                        .get_mut(start + column)
                        .ok_or("missing destination pixel")? = value;
                }
            }
        } else {
            decode_tall_column(&mut image, column, bytes)
                .map_err(|error| format!("column {column} {error}"))?;
            decoded.insert(offset, column);
        }
    }
    Ok(image)
}

fn decode_tall_column(
    image: &mut IndexedImage,
    column: usize,
    bytes: &[u8],
) -> Result<(), String> {
    let height = usize::from(image.height);
    let mut position = column_offset(bytes, column)?;
    let mut previous_top = None::<usize>;
    loop {
        let top_delta = *bytes.get(position).ok_or("has no terminator")?;
        if top_delta == 0xFF {
            return Ok(());
        }
        let length =
            *bytes.get(position + 1).ok_or("has a truncated post header")?;
        let (top_delta, length) = (usize::from(top_delta), usize::from(length));
        let top = match previous_top {
            Some(previous) if height > 255 && top_delta <= previous => {
                previous + top_delta
            }
            _ => top_delta,
        };
        previous_top = Some(top);
        if top + length > height {
            return Err(format!(
                "resolved post at row {top} with length {length} exceeds picture height {height}"
            ));
        }
        let pixel_start = position + 3;
        let pixels = bytes
            .get(pixel_start..pixel_start + length)
            .ok_or("has truncated post pixels")?;
        draw_post(image, column, top, pixels)?;
        position += 4 + length;
    }
}

/// Reads where a column's posts start from the picture's offset table.
fn column_offset(bytes: &[u8], column: usize) -> Result<usize, String> {
    let offset = bytes
        .get(8 + column * 4..)
        .and_then(|table| table.first_chunk())
        .ok_or("offset is outside the picture")?;
    let offset = i32::from_le_bytes(*offset);
    usize::try_from(offset).map_err(|_| format!("has negative offset {offset}"))
}

fn draw_post(
    image: &mut IndexedImage,
    column: usize,
    top: usize,
    pixels: &[u8],
) -> Result<(), String> {
    for (row, &post_pixel) in (top..).zip(pixels) {
        let at = row * usize::from(image.width) + column;
        let (pixel, alpha) = image
            .pixels
            .get_mut(at)
            .zip(image.coverage.get_mut(at))
            .ok_or("resolved pixel is outside the picture")?;
        *pixel = post_pixel;
        *alpha = 255;
    }
    Ok(())
}
