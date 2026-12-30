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

/// The draw offsets that a PNG brings, left and top. Source: ZDoom's `grAb`
/// chunk.
pub(crate) fn offsets(bytes: &[u8]) -> Option<[i16; 2]> {
    let mut rest = bytes.get(SIGNATURE.len()..)?;
    loop {
        let (length, after) = rest.split_first_chunk::<4>()?;
        let (kind, data) = after.split_first_chunk::<4>()?;
        let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
        match kind {
            b"grAb" => {
                let (left, after) = data.split_first_chunk::<4>()?;
                let (top, _) = after.split_first_chunk::<4>()?;
                let offset = |it| i16::try_from(i32::from_be_bytes(it)).ok();
                return Some([offset(*left)?, offset(*top)?]);
            }
            // It comes before the pixels.
            b"IDAT" | b"IEND" => return None,
            // The checksum follows the data.
            _ => rest = data.get(length.checked_add(4)?..)?,
        }
    }
}

/// Decodes a PNG into RGBA8 with bounded dimensions and decoder allocation.
pub(crate) fn decode(bytes: &[u8]) -> Result<PngImage, String> {
    let mut decoder = ::png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(::png::Limits::default());
    decoder.set_transformations(::png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("could not read PNG header: {error}"))?;
    let (width, height) = checked_size(reader.info())?;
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

    let pixels = expand_to_rgba(
        &decoded,
        frame.color_type,
        usize::from(width) * usize::from(height),
    )?;
    Ok(PngImage { width, height, pixels })
}

fn checked_size(info: &::png::Info<'_>) -> Result<(u16, u16), String> {
    let width = usize::try_from(info.width)
        .map_err(|_| format!("PNG width {} is too large", info.width))?;
    let height = usize::try_from(info.height)
        .map_err(|_| format!("PNG height {} is too large", info.height))?;
    if width.checked_mul(height).is_none_or(|count| count > MAX_PIXELS) {
        return Err("PNG dimensions exceed the decoded pixel limit".to_owned());
    }
    let width = u16::try_from(width)
        .map_err(|_| "PNG width exceeds 65535 pixels".to_owned())?;
    let height = u16::try_from(height)
        .map_err(|_| "PNG height exceeds 65535 pixels".to_owned())?;
    Ok((width, height))
}

/// Expands 8-bit samples of any color type but indexed to RGBA8.
fn expand_to_rgba(
    samples: &[u8],
    color_type: ::png::ColorType,
    pixel_count: usize,
) -> Result<Vec<u8>, String> {
    if color_type == ::png::ColorType::Indexed {
        return Err("PNG palette indices were not expanded".to_owned());
    }
    let channels = color_type.samples();
    let expected_bytes = pixel_count
        .checked_mul(channels)
        .ok_or_else(|| "PNG pixel byte count overflowed".to_owned())?;
    let samples = samples
        .get(..expected_bytes)
        .ok_or_else(|| "PNG pixel data is truncated".to_owned())?;
    let capacity = pixel_count
        .checked_mul(4)
        .ok_or_else(|| "PNG RGBA byte count overflowed".to_owned())?;
    let mut pixels = Vec::with_capacity(capacity);
    for sample in samples.chunks_exact(channels) {
        let rgba = match *sample {
            [gray] => [gray, gray, gray, 255],
            [gray, alpha] => [gray, gray, gray, alpha],
            [red, green, blue] => [red, green, blue, 255],
            [red, green, blue, alpha] => [red, green, blue, alpha],
            _ => {
                return Err(
                    "PNG scanline has an invalid pixel width".to_owned()
                );
            }
        };
        pixels.extend_from_slice(&rgba);
    }
    Ok(pixels)
}
