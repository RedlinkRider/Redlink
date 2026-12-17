use std::io::Cursor;

use redlink_render::Screenshot;

use super::{DevToolError, compare_png};

#[test]
fn compares_decoded_pixels_and_dimensions() {
    let mut current = Screenshot {
        width: 2,
        height: 1,
        rgba: vec![10, 20, 30, 255, 40, 50, 60, 255],
    };
    let mut baseline = Vec::new();
    let mut encoder = png::Encoder::new(&mut baseline, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[10, 20, 30, 40, 50, 60])
        .unwrap();
    let compare =
        |current: &Screenshot| compare_png(current, Cursor::new(&baseline));
    compare(&current).unwrap();
    current.rgba = vec![0; 8];
    assert!(matches!(compare(&current), Err(DevToolError::SnapshotPixels(2))));
    current.width = 1;
    assert!(matches!(
        compare(&current),
        Err(DevToolError::SnapshotDimensions { .. })
    ));
    assert!(matches!(
        compare_png(&current, Cursor::new(b"invalid")),
        Err(DevToolError::PngDecode(_))
    ));
}
