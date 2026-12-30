use super::{cuts_out, has_transparent_texels, sky_cap_colors, sky_edges};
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
        colors: None,
        drawn_size: None,
        sky_projection: Default::default(),
        cut_out: true,
        translucency: None,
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
        colors: None,
        drawn_size: None,
        sky_projection: Default::default(),
        cut_out: true,
        translucency: None,
    };
    let [[red, ..], _] = sky_cap_colors(&material, &lit_row);
    assert!((red - 0.5).abs() < 0.01, "{red}");
    // A fully transparent texture spans its height and caps in black.
    let texels = [1, 0];
    let material = SceneMaterial {
        width: 1,
        height: 1,
        texels: &texels,
        colors: None,
        drawn_size: None,
        sky_projection: Default::default(),
        cut_out: true,
        translucency: None,
    };
    assert_eq!(sky_edges(&material), [0, 1]);
    assert_eq!(
        sky_cap_colors(&material, &lit_row),
        [[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
    );
}

#[test]
fn sky_caps_average_up_to_24_rows_but_never_past_half_the_sky() {
    let mut lit_row = vec![0_u8; PALETTE_SIZE as usize * 4];
    lit_row[4..8].copy_from_slice(&[255, 255, 255, 255]);
    // 60 rows: 24 white at the top, 12 black, 24 black at the bottom.
    let texels: Vec<u8> =
        (0..60).flat_map(|row| [u8::from(row < 24), 255]).collect();
    let material = SceneMaterial {
        width: 1,
        height: 60,
        texels: &texels,
        colors: None,
        drawn_size: None,
        sky_projection: Default::default(),
        cut_out: true,
        translucency: None,
    };
    assert_eq!(
        sky_cap_colors(&material, &lit_row),
        [[1.0, 1.0, 1.0, 0.0], [0.0, 0.0, 0.0, 60.0]]
    );
    // Over 8 rows each cap takes 4: of rows 4 to 7, only row 4 is white.
    let texels: Vec<u8> =
        (0..8).flat_map(|row| [u8::from(row < 5), 255]).collect();
    let material = SceneMaterial { height: 8, texels: &texels, ..material };
    assert_eq!(
        sky_cap_colors(&material, &lit_row),
        [[1.0, 1.0, 1.0, 0.0], [0.25, 0.25, 0.25, 8.0]]
    );
    // Drawn at 80 rows, those four stand for 40 and the cap takes two.
    let material = SceneMaterial { drawn_size: Some([10, 80]), ..material };
    assert_eq!(
        sky_cap_colors(&material, &lit_row),
        [[1.0, 1.0, 1.0, 0.0], [0.0, 0.0, 0.0, 80.0]]
    );
}

#[test]
fn only_cut_out_materials_with_transparent_texels_discard() {
    let texels = [7, 255, 0, 0];
    let material = |cut_out| SceneMaterial {
        width: 2,
        height: 1,
        texels: &texels,
        colors: None,
        drawn_size: None,
        sky_projection: Default::default(),
        cut_out,
        translucency: None,
    };
    assert!(cuts_out(&material(true)));
    assert!(!cuts_out(&material(false)));
}

#[test]
fn only_texels_the_shader_discards_make_a_material_masked() {
    assert!(!has_transparent_texels(&[7, 255, 9, 128]));
    assert!(has_transparent_texels(&[7, 255, 9, 127]));
    assert!(has_transparent_texels(&[0, 0]));
    assert!(!has_transparent_texels(&[]));
}

#[test]
fn sky_caps_take_the_palette_index_nearest_their_average() {
    let mut lit_row = vec![0_u8; PALETTE_SIZE as usize * 4];
    lit_row[4..8].copy_from_slice(&[255, 0, 0, 255]);
    lit_row[8..12].copy_from_slice(&[0, 0, 255, 255]);
    lit_row[12..16].copy_from_slice(&[200, 40, 40, 255]);
    // The top row averages one bright red and two dark reds, nearest the
    // dark red, index 3; the bottom row is pure blue, index 2.
    let texels = [1, 255, 3, 255, 3, 255, 2, 255, 2, 255, 2, 255];
    let material = SceneMaterial {
        width: 3,
        height: 2,
        texels: &texels,
        colors: None,
        drawn_size: None,
        sky_projection: Default::default(),
        cut_out: true,
        translucency: None,
    };
    assert_eq!(
        super::sky_cap_indices(&material, &lit_row),
        [[3.0, 0.0, 0.0, 0.0], [2.0, 0.0, 0.0, 2.0]]
    );
}
