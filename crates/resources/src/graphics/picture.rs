use crustywad::ParseOptions;
use crustywad::gfx::Picture;
#[cfg(not(target_arch = "wasm32"))]
use std::panic::resume_unwind;

use super::{IndexedImage, Palette, coverage_bytes};
use crate::{ResourceError, ResourceId, ResourceStore};

impl ResourceStore {
    /// Strictly decodes a classic Doom picture or sprite entry.
    ///
    /// PNG pictures require [`Self::decode_picture_with_palette`].
    pub fn decode_picture(
        &self,
        id: ResourceId,
    ) -> Result<IndexedImage, ResourceError> {
        self.decode_picture_with_optional_palette(id, None)
    }

    /// Decodes a picture or sprite, using `palette` to index PNG resources.
    /// Classic Doom patch data already contains palette indices and ignores
    /// this argument.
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
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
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

        let picture = Picture::parse(bytes, &ParseOptions::default())
            .map_err(|error| self.graphics_error(id, "picture", error))?;
        if picture.height <= u8::MAX.into() {
            let image = picture.to_indexed();
            return Ok(IndexedImage {
                width: image.width,
                height: image.height,
                left_offset: picture.left_offset,
                top_offset: picture.top_offset,
                pixels: image.pixels,
                coverage: coverage_bytes(&image.mask),
            });
        }

        let image = decode_tall_picture(&picture, bytes)
            .map_err(|error| self.graphics_error(id, "picture", error))?;
        Ok(image)
    }
}

/// Maps any decoded PNG through PLAYPAL for the existing indexed renderer.
fn decode_png_picture(
    bytes: &[u8],
    palette: &Palette,
) -> Result<IndexedImage, String> {
    let image = crate::png::decode(bytes)?;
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
    Ok(IndexedImage {
        width: image.width,
        height: image.height,
        left_offset: 0,
        top_offset: 0,
        pixels,
        coverage,
    })
}

/// Builds a bounded 5-bit-per-channel nearest-color lookup for PLAYPAL.
fn palette_lookup(palette: &Palette) -> Vec<u8> {
    let mut lookup = vec![0; 32 * 32 * 32];
    for red in 0..32_u8 {
        for green in 0..32_u8 {
            for blue in 0..32_u8 {
                let color = [red * 8 + 4, green * 8 + 4, blue * 8 + 4];
                let mut closest = (u32::MAX, 0_u8);
                for (index, candidate) in palette.colors.iter().enumerate() {
                    let distance = color
                        .iter()
                        .zip(candidate)
                        .map(|(channel, target)| {
                            let delta =
                                i32::from(*channel) - i32::from(*target);
                            (delta * delta) as u32
                        })
                        .sum();
                    if distance < closest.0 {
                        closest = (distance, u8::try_from(index).unwrap_or(0));
                    }
                }
                let index = usize::from(red) * 1024
                    + usize::from(green) * 32
                    + usize::from(blue);
                if let Some(slot) = lookup.get_mut(index) {
                    *slot = closest.1;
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

/// Decodes relative post offsets used by tall classic patches. `Picture::parse`
/// validates every column first; this pass rereads its post headers so empty
/// posts still advance the relative offset.
fn decode_tall_picture(
    picture: &Picture,
    bytes: &[u8],
) -> Result<IndexedImage, String> {
    let width = usize::from(picture.width);
    let height = usize::from(picture.height);
    let pixel_count = width.checked_mul(height).ok_or_else(|| {
        format!(
            "picture dimensions {}x{} overflow",
            picture.width, picture.height
        )
    })?;
    let mut pixels = vec![0; pixel_count];
    let mut coverage = vec![0; pixel_count];

    for column_index in 0..width {
        let table_start = 8 + column_index * 4;
        let offset_bytes =
            bytes.get(table_start..table_start + 4).ok_or_else(|| {
                format!("column {column_index} offset is outside the picture")
            })?;
        let raw_offset =
            i32::from_le_bytes(offset_bytes.try_into().map_err(|_| {
                format!("column {column_index} offset is truncated")
            })?);
        let mut position = usize::try_from(raw_offset).map_err(|_| {
            format!("column {column_index} has negative offset {raw_offset}")
        })?;
        let mut previous_top = None::<usize>;
        loop {
            let raw_top = *bytes.get(position).ok_or_else(|| {
                format!("column {column_index} has no terminator")
            })?;
            if raw_top == 0xFF {
                break;
            }
            let length =
                usize::from(*bytes.get(position + 1).ok_or_else(|| {
                    format!("column {column_index} has a truncated post header")
                })?);
            let top_delta = usize::from(raw_top);
            let top = match previous_top {
                Some(previous) if top_delta <= previous => previous + top_delta,
                _ => top_delta,
            };
            previous_top = Some(top);
            let end = top + length;
            if end > height {
                return Err(format!(
                    "column {column_index} resolved post at row {top} with length {} exceeds picture height {height}",
                    length
                ));
            }
            let pixel_start = position + 3;
            let post_pixels = bytes
                .get(pixel_start..pixel_start + length)
                .ok_or_else(|| {
                    format!("column {column_index} has truncated post pixels")
                })?;
            for (offset, &pixel) in post_pixels.iter().enumerate() {
                let index = (top + offset) * width + column_index;
                let Some((pixel_slot, coverage_slot)) =
                    pixels.get_mut(index).zip(coverage.get_mut(index))
                else {
                    return Err(format!(
                        "column {column_index} resolved pixel is outside the picture"
                    ));
                };
                *pixel_slot = pixel;
                *coverage_slot = 255;
            }
            position += 4 + length;
        }
    }

    Ok(IndexedImage {
        width: picture.width,
        height: picture.height,
        left_offset: picture.left_offset,
        top_offset: picture.top_offset,
        pixels,
        coverage,
    })
}
