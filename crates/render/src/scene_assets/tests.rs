use redlink_resources::IndexedImage;

use super::*;

#[test]
fn material_texels_pair_each_palette_index_with_its_coverage() {
    let image = IndexedImage {
        width: 2,
        height: 1,
        left_offset: 0,
        top_offset: 0,
        pixels: vec![7, 9],
        coverage: vec![255, 0],
        colors: None,
    };

    assert_eq!(
        MaterialTexels::from_image(&image),
        MaterialTexels {
            width: 2,
            height: 1,
            texels: vec![7, 255, 9, 0],
            colors: None
        }
    );
}
