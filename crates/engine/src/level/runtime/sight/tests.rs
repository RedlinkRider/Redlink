use super::SightBody;
use crate::level::runtime::{MapPoint, RuntimeLevel, TWO_SIDED};
use redlink_resources::MapNodeChild;

const LOOKER: SightBody = SightBody {
    position: MapPoint { x: 64.0, y: 0.0 },
    feet_z: 0.0,
    height: 56.0,
};

fn target(feet_z: f64) -> SightBody {
    SightBody { position: MapPoint { x: -64.0, y: 0.0 }, feet_z, height: 56.0 }
}

/// Two sectors split by the line `x = 0`: sector 0 east, sector 1 west.
fn split_level(
    far: (f64, f64),
    flags: u32,
    back: Option<usize>,
) -> RuntimeLevel {
    let point = |x, y| MapPoint { x, y };
    RuntimeLevel::test_level_with_bsp(
        &[(0.0, 128.0), far],
        &[
            (point(0.0, -64.0), point(0.0, 64.0), Some(0), back, flags),
            (point(128.0, -64.0), point(128.0, 64.0), Some(0), None, 0),
            (point(-128.0, 64.0), point(-128.0, -64.0), Some(1), None, 0),
        ],
        &[(
            point(0.0, -64.0),
            point(0.0, 1.0),
            MapNodeChild::Subsector(0),
            MapNodeChild::Subsector(1),
        )],
        &[0, 1],
        point(64.0, 0.0),
    )
}

#[test]
fn open_lines_and_low_steps_keep_sight() {
    let level = split_level((0.0, 128.0), TWO_SIDED, Some(1));
    assert!(level.check_sight(LOOKER, target(0.0)));
    let level = split_level((24.0, 128.0), TWO_SIDED, Some(1));
    assert!(level.check_sight(LOOKER, target(24.0)));
}

#[test]
fn solid_lines_and_closed_openings_block_sight() {
    assert!(
        !split_level((0.0, 128.0), 0, None).check_sight(LOOKER, target(0.0))
    );
    assert!(
        !split_level((0.0, 128.0), 0, Some(1)).check_sight(LOOKER, target(0.0))
    );
    let closed = split_level((128.0, 128.0), TWO_SIDED, Some(1));
    assert!(!closed.check_sight(LOOKER, target(128.0)));
}

#[test]
fn a_ledge_edge_hides_a_target_standing_back_on_it() {
    let level = split_level((100.0, 256.0), TWO_SIDED, Some(1));
    assert!(!level.check_sight(LOOKER, target(100.0)));
    let near_edge =
        SightBody { position: MapPoint { x: -8.0, y: 0.0 }, ..target(100.0) };
    assert!(level.check_sight(LOOKER, near_edge));
}

#[test]
fn reject_bits_block_sight_between_their_sectors_only() {
    let mut level = split_level((0.0, 128.0), TWO_SIDED, Some(1));
    level.reject = vec![0b0000_0010];
    assert!(!level.check_sight(LOOKER, target(0.0)));
    let beside =
        SightBody { position: MapPoint { x: 32.0, y: 0.0 }, ..target(0.0) };
    assert!(level.check_sight(LOOKER, beside));
}
