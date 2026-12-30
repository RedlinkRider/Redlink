use std::f64::consts::FRAC_PI_2;

use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::movers::tests::{ROOM_A, ROOM_B, corridor, p};

const NONE: PlacedFlat = PlacedFlat { offset: [0.0; 2], angle: 0.0 };

/// The flats that lines 30 units to the north, given by special and tag, place
/// in sectors with the tags 5 and 6.
fn placed(
    compat: CompatLevel,
    lines: &[(i32, i32)],
) -> Vec<(usize, [PlacedFlat; 2])> {
    let line = (p(0., 500.), p(0., 530.), Some(ROOM_A), None, 0);
    let mut level = corridor(128., p(-60., 0.), &vec![line; lines.len()]);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    for (index, &(special, tag)) in lines.iter().enumerate() {
        level.set_test_line_special(10 + index, special);
        level.set_test_line_tag(10 + index, tag);
    }
    level.set_test_sector_tag(ROOM_A, 5);
    level.set_test_sector_tag(ROOM_B, 6);
    placed_flats(&level)
        .into_iter()
        .map(|(sector, flats)| (sector.index(), flats))
        .collect()
}

#[test]
fn each_line_shifts_or_turns_the_flats_of_its_number() {
    let shift = PlacedFlat { offset: [0.0, 30.0], ..NONE };
    let turn = PlacedFlat { angle: FRAC_PI_2, ..NONE };
    let both = PlacedFlat { angle: FRAC_PI_2, ..shift };
    for (first, flat) in [(2048, shift), (2051, turn), (2054, both)] {
        for (special, flats) in [
            (first, [flat, NONE]),
            (first + 1, [NONE, flat]),
            (first + 2, [flat, flat]),
        ] {
            for compat in [CompatLevel::Mbf21, CompatLevel::Id24] {
                let seen = placed(compat, &[(special, 5)]);
                assert_eq!(seen, [(ROOM_A, flats)], "line {special}");
            }
            assert!(placed(CompatLevel::Mbf, &[(special, 5)]).is_empty());
        }
    }
}

#[test]
fn several_lines_add_up_and_one_without_a_tag_does_nothing() {
    let lines = [(2048, 5), (2050, 5), (2051, 5), (2052, 6), (2050, 0)];
    let floor = PlacedFlat { offset: [0.0, 60.0], angle: FRAC_PI_2 };
    let ceiling = PlacedFlat { offset: [0.0, 30.0], ..NONE };
    let turned = PlacedFlat { angle: FRAC_PI_2, ..NONE };
    assert_eq!(
        placed(CompatLevel::Id24, &lines),
        [(ROOM_A, [floor, ceiling]), (ROOM_B, [NONE, turned])]
    );
}
