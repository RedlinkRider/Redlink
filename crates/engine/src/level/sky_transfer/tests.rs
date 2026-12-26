use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::movers::tests::{DOOR, ROOM_A, ROOM_B, corridor, p};

/// The skies that lines, given by special and tag, give sectors with the tags
/// 0, 5 and 6. The front side of line `n` is sidedef `20 + n`.
fn skies(
    compat: CompatLevel,
    lines: &[(i32, i32)],
) -> Vec<(usize, usize, bool)> {
    let line = (p(0., 500.), p(8., 500.), Some(ROOM_A), None, 0);
    let mut level = corridor(128., p(-60., 0.), &vec![line; lines.len()]);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    for (index, &(special, tag)) in lines.iter().enumerate() {
        level.set_test_line_special(10 + index, special);
        level.set_test_line_tag(10 + index, tag);
        level.set_test_line_sidedef(10 + index, 20 + index, [0; 2]);
    }
    for (sector, tag) in [(DOOR, 0), (ROOM_A, 5), (ROOM_B, 6)] {
        level.set_test_sector_tag(sector, tag);
    }
    sky_transfers(&level)
        .into_iter()
        .map(|(sector, sky)| (sector.index(), sky.sidedef, sky.mirrored))
        .collect()
}

#[test]
fn lines_271_and_272_give_the_tagged_sectors_a_sky() {
    let lines = [(271, 5), (272, 6), (271, 0), (1, 0)];
    assert_eq!(
        skies(CompatLevel::Boom, &lines),
        [(DOOR, 22, false), (ROOM_A, 20, false), (ROOM_B, 21, true)]
    );
    assert!(skies(CompatLevel::Doom19, &lines).is_empty());
}

#[test]
fn the_last_line_counts() {
    let lines = [(271, 5), (272, 5)];
    assert_eq!(skies(CompatLevel::Boom, &lines), [(ROOM_A, 21, true)]);
}
