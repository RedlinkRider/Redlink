use super::{has_transparent_texels, sky_cap_colors, sky_edges};
use crate::{PALETTE_SIZE, SceneMaterial};

#[test]
fn sky_caps_average_the_covered_edge_rows_in_linear_light() {
    let mut lit_row = vec![0_u8; PALETTE_SIZE as usize * 4];
    lit_row[4..8].copy_from_slice(&[255, 0, 0, 255]);
    lit_row[8..12].copy_from_slice(&[0, 0, 255, 255]);
    lit_row[12..16].copy_from_slice(&[255, 255, 255, 255]);
    // Top row: index 1, index 2 and a transparent index 3. Middle row: never
    // averaged. Bottom covered row: index 3 twice and a transparent index 1.
    // A transparent last row is no part of the sky.
    let texels = [
        1, 255, 2, 255, 3, 0, //
        2, 255, 2, 255, 2, 255, //
        3, 255, 3, 255, 1, 0, //
        1, 0, 1, 0, 1, 0,
    ];
    let material = SceneMaterial {
        width: 3,
        height: 4,
        texels: &texels,
        sky_projection: false,
    };
    assert_eq!(sky_edges(&material), [0, 3]);
    // The fourth component is the edge: the top row, one past the bottom.
    assert_eq!(
        sky_cap_colors(&material, &lit_row),
        [[0.5, 0.0, 0.5, 0.0], [1.0, 1.0, 1.0, 3.0]]
    );
    // Averaging is linear, not on sRGB-encoded values.
    lit_row[4..8].copy_from_slice(&[188, 188, 188, 255]);
    let texels = [1, 255];
    let material = SceneMaterial {
        width: 1,
        height: 1,
        texels: &texels,
        sky_projection: false,
    };
    let [[red, ..], _] = sky_cap_colors(&material, &lit_row);
    assert!((red - 0.5).abs() < 0.01, "{red}");
    // A fully transparent texture spans its height and caps in black.
    let texels = [1, 0];
    let material = SceneMaterial {
        width: 1,
        height: 1,
        texels: &texels,
        sky_projection: false,
    };
    assert_eq!(sky_edges(&material), [0, 1]);
    assert_eq!(
        sky_cap_colors(&material, &lit_row),
        [[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
    );
}

#[test]
fn only_texels_the_shader_discards_make_a_material_masked() {
    assert!(!has_transparent_texels(&[7, 255, 9, 128]));
    assert!(has_transparent_texels(&[7, 255, 9, 127]));
    assert!(has_transparent_texels(&[0, 0]));
    assert!(!has_transparent_texels(&[]));
}
