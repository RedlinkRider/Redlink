//! Wall texture offsets and the classic pegging anchors of each wall part.

use super::*;

const LOWER_UNPEGGED: u32 = 0x10;
const UPPER_UNPEGGED: u32 = 0x08;
const X_OFFSET: i32 = 16;
const Y_OFFSET: i32 = 8;

/// Height, texture coordinate and anchor of every emitted vertex.
type Corner = (f32, [f32; 2], Option<TextureAnchor>);

/// Front side vertices of a 64-unit line with a 64 by 64 texture.
///
/// The front sector spans 0 to 128. A two-sided line opens onto a back
/// sector spanning 32 to 96, so only the front side has a lower span
/// from 0 to 32 and an upper span from 96 to 128.
fn front_corners(flags: u32, two_sided: bool) -> Vec<Corner> {
    let wall = LumpName::parse("WALLA").unwrap();
    let line = MapLinedef {
        start: 0,
        end: 1,
        front: Some(0),
        back: two_sided.then_some(1),
        flags,
        special: 0,
        tag: 0,
    };
    let side = |sector| MapSidedef {
        sector,
        x_offset: X_OFFSET,
        y_offset: Y_OFFSET,
        upper: two_sided.then_some(wall),
        lower: two_sided.then_some(wall),
        middle: (!two_sided).then_some(wall),
    };
    let sector = |floor_height, ceiling_height| MapSector {
        floor_height,
        ceiling_height,
        floor_flat: None,
        ceiling_flat: None,
        light_level: 255,
        special: 0,
        tag: 0,
    };
    let mut vertices = Vec::new();
    append_line_walls(
        (0, line),
        [0, 0],
        [0, 0],
        [true; 2],
        redlink_resources::MapVertex { x: 0.0, y: 0.0 },
        redlink_resources::MapVertex { x: 64.0, y: 0.0 },
        &[side(0), side(1)],
        &[sector(0, 128), sector(32, 96)],
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
        &TextureRules::classic().switches,
        &FlatCatalog::default(),
        &mut vertices,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut Vec::new(),
        &texture_catalog(),
    )
    .unwrap();
    vertices
        .iter()
        .map(|vertex| (vertex.position.y, vertex.uv, vertex.texture_anchor))
        .collect()
}

/// The expected quad from `bottom` to `top`, with its texture's top edge
/// at `anchor` plus `anchor_offset` map units.
fn quad(
    [bottom, top]: [f32; 2],
    anchor: ScenePlane,
    anchor_height: f32,
    anchor_offset: f32,
) -> [Corner; 4] {
    let texture_anchor = Some(TextureAnchor {
        plane: anchor,
        offset: anchor_offset,
        texture_height: 64.0,
    });
    let row = |height: f32| (anchor_height + anchor_offset - height) / 64.0;
    let u0 = X_OFFSET as f32 / 64.0;
    let u1 = u0 + 1.0;
    [
        (bottom, [u0, row(bottom)], texture_anchor),
        (bottom, [u1, row(bottom)], texture_anchor),
        (top, [u1, row(top)], texture_anchor),
        (top, [u0, row(top)], texture_anchor),
    ]
}

#[test]
fn middle_texture_hangs_from_the_ceiling_unless_lower_unpegged() {
    let offset = Y_OFFSET as f32;
    let ceiling = ScenePlane::ceiling(0);
    let floor = ScenePlane::floor(0);

    assert_eq!(
        front_corners(0, false),
        quad([0.0, 128.0], ceiling, 128.0, offset)
    );
    // The texture's bottom edge stands on the floor.
    assert_eq!(
        front_corners(LOWER_UNPEGGED, false),
        quad([0.0, 128.0], floor, 0.0, 64.0 + offset)
    );
}

#[test]
fn lower_texture_starts_at_the_higher_floor_unless_lower_unpegged() {
    let offset = Y_OFFSET as f32;

    assert_eq!(
        front_corners(0, true)[..4],
        quad([0.0, 32.0], ScenePlane::floor(1), 32.0, offset)
    );
    // Unpegged, the lower texture continues from the front ceiling.
    assert_eq!(
        front_corners(LOWER_UNPEGGED, true)[..4],
        quad([0.0, 32.0], ScenePlane::ceiling(0), 128.0, offset)
    );
}

#[test]
fn upper_texture_stands_on_the_lower_ceiling_unless_upper_unpegged() {
    let offset = Y_OFFSET as f32;

    // The texture's bottom edge rests on the back ceiling.
    assert_eq!(
        front_corners(0, true)[4..],
        quad([96.0, 128.0], ScenePlane::ceiling(1), 96.0, 64.0 + offset)
    );
    assert_eq!(
        front_corners(UPPER_UNPEGGED, true)[4..],
        quad([96.0, 128.0], ScenePlane::ceiling(0), 128.0, offset)
    );
}

#[test]
fn pegging_flags_affect_only_their_own_wall_part() {
    let pegged = front_corners(0, true);

    assert_eq!(front_corners(UPPER_UNPEGGED, true)[..4], pegged[..4]);
    assert_eq!(front_corners(LOWER_UNPEGGED, true)[4..], pegged[4..]);
}
