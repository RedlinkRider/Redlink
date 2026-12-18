//! Exact pixel comparisons for snapshot regression images.

use std::io::{BufRead, Seek};

use redlink_render::Screenshot;

use crate::DevToolError;

/// Compares a captured view with the decoded pixels of its reference PNG.
pub fn compare_png(
    current: &Screenshot,
    baseline: impl BufRead + Seek,
) -> Result<(), DevToolError> {
    let mut decoder = png::Decoder::new(baseline);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let (width, height) = reader.info().size();
    if (width, height) != (current.width, current.height) {
        return Err(DevToolError::SnapshotDimensions {
            expected: (width, height),
            actual: (current.width, current.height),
        });
    }
    let size =
        reader.output_buffer_size().ok_or(DevToolError::BaselineFormat)?;
    let mut data = vec![0; size];
    let frame = reader.next_frame(&mut data)?;
    reader.finish()?;
    let colors = frame.color_type;
    if colors == png::ColorType::Indexed {
        return Err(DevToolError::BaselineFormat);
    }
    let differing = data
        .get(..frame.buffer_size())
        .ok_or(DevToolError::BaselineFormat)?
        .chunks_exact(colors.samples())
        .zip(
            current
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel.as_slice()),
        )
        .filter(|(expected, actual)| match (colors, *expected) {
            (png::ColorType::Rgba, rgba) => rgba != *actual,
            (png::ColorType::Rgb, [r, g, b]) => [*r, *g, *b, 255] != *actual,
            (png::ColorType::GrayscaleAlpha, [l, a]) => {
                [*l, *l, *l, *a] != *actual
            }
            (png::ColorType::Grayscale, [l]) => [*l, *l, *l, 255] != *actual,
            _ => true,
        })
        .count();
    if differing == 0 {
        Ok(())
    } else {
        Err(DevToolError::SnapshotPixels(differing))
    }
}

#[cfg(test)]
mod tests;
