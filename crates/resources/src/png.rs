//! Bounded decoding for standard PNG resources, independent of lump policy.

use std::io::Cursor;

/// Largest picture that is decoded, in pixels.
pub(crate) const MAX_PIXELS: usize = 1 << 24;

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// A decoded PNG normalized to row-major RGBA8 pixels.
pub(crate) struct PngImage {
    pub(crate) width: u16,
    pub(crate) height: u16,
    pub(crate) pixels: Vec<u8>,
}

pub(crate) fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(SIGNATURE)
}

/// Decodes a PNG into RGBA8 with bounded dimensions and decoder allocation.
pub(crate) fn decode(bytes: &[u8]) -> Result<PngImage, String> {
    let mut decoder = ::png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(::png::Limits::default());
    decoder.set_transformations(::png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("could not read PNG header: {error}"))?;
    let info = reader.info();
    let width = usize::try_from(info.width)
        .map_err(|_| format!("PNG width {} is too large", info.width))?;
    let height = usize::try_from(info.height)
        .map_err(|_| format!("PNG height {} is too large", info.height))?;
    let pixel_count = width
        .checked_mul(height)
        .filter(|count| *count <= MAX_PIXELS)
        .ok_or_else(|| {
            "PNG dimensions exceed the decoded pixel limit".to_owned()
        })?;
    let width = u16::try_from(width)
        .map_err(|_| "PNG width exceeds 65535 pixels".to_owned())?;
    let height = u16::try_from(height)
        .map_err(|_| "PNG height exceeds 65535 pixels".to_owned())?;
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG output buffer size overflowed".to_owned())?;
    let mut decoded = vec![0; buffer_size];
    let frame = reader
        .next_frame(&mut decoded)
        .map_err(|error| format!("could not decode PNG pixels: {error}"))?;
    if frame.bit_depth != ::png::BitDepth::Eight
        || frame.width != u32::from(width)
        || frame.height != u32::from(height)
    {
        return Err(format!(
            "unexpected PNG frame {:?} {:?} {}x{}",
            frame.color_type, frame.bit_depth, frame.width, frame.height
        ));
    }

    let channels = match frame.color_type {
        ::png::ColorType::Grayscale => 1,
        ::png::ColorType::GrayscaleAlpha => 2,
        ::png::ColorType::Rgb => 3,
        ::png::ColorType::Rgba => 4,
        ::png::ColorType::Indexed => {
            return Err("PNG palette indices were not expanded".to_owned());
        }
    };
    let expected_bytes = pixel_count
        .checked_mul(channels)
        .ok_or_else(|| "PNG pixel byte count overflowed".to_owned())?;
    let decoded = decoded
        .get(..expected_bytes)
        .ok_or_else(|| "PNG pixel data is truncated".to_owned())?;
    let rgba_capacity = pixel_count
        .checked_mul(4)
        .ok_or_else(|| "PNG RGBA byte count overflowed".to_owned())?;
    let mut pixels = Vec::with_capacity(rgba_capacity);
    for sample in decoded.chunks_exact(channels) {
        match (frame.color_type, sample) {
            (::png::ColorType::Grayscale, [gray]) => {
                pixels.extend_from_slice(&[*gray, *gray, *gray, 255]);
            }
            (::png::ColorType::GrayscaleAlpha, [gray, alpha]) => {
                pixels.extend_from_slice(&[*gray, *gray, *gray, *alpha]);
            }
            (::png::ColorType::Rgb, [red, green, blue]) => {
                pixels.extend_from_slice(&[*red, *green, *blue, 255]);
            }
            (::png::ColorType::Rgba, [red, green, blue, alpha]) => {
                pixels.extend_from_slice(&[*red, *green, *blue, *alpha]);
            }
            _ => {
                return Err(
                    "PNG scanline has an invalid pixel width".to_owned()
                );
            }
        }
    }

    Ok(PngImage { width, height, pixels })
}
