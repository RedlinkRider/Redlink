use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{MapPoint, TWO_SIDED};
use crate::movers::tests::{DOOR, ROOM_A, ROOM_B, WEST_DOOR_LINE, corridor, p};

const TAG: i32 = 7;

/// A corridor whose room A has the planes of each of `controls` by a line 242.
fn level(compat: CompatLevel, controls: &[usize]) -> RuntimeLevel {
    let extra: Vec<_> = controls
        .iter()
        .map(|&front| (p(0., 500.), p(8., 500.), Some(front), None, 0))
        .collect();
    let mut level = corridor(128., p(-60., 0.), &extra);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    for line in 10..10 + controls.len() {
        level.set_test_line_special(line, 242);
        level.set_test_line_tag(line, TAG);
    }
    level.set_test_sector_tag(ROOM_A, TAG);
    level.set_test_start();
    level
}

fn control(level: &RuntimeLevel, sector: usize) -> Option<RuntimeSectorId> {
    level.control_sector(level.sector_id(sector)?)
}

#[test]
fn line_242_gives_the_tagged_sectors_the_planes_of_its_front() {
    let boom = level(CompatLevel::Boom, &[DOOR, ROOM_B]);
    // The last line counts.
    assert_eq!(control(&boom, ROOM_A), boom.sector_id(ROOM_B));
    assert_eq!(control(&boom, DOOR), None);
    let doom = level(CompatLevel::Doom19, &[ROOM_B]);
    assert_eq!(control(&doom, ROOM_A), None);
}

#[test]
fn the_last_sidedef_names_the_colormaps_of_a_control_sector() {
    let mut level = level(CompatLevel::Boom, &[DOOR, ROOM_B, DOOR]);
    for (line, sidedef) in [(10, 25), (11, 21), (12, 24)] {
        level.set_test_line_sidedef(line, sidedef, [0; 2]);
    }
    let expected = [(DOOR, 25), (ROOM_B, 21)]
        .map(|(sector, side)| (level.sector_id(sector).unwrap(), side));
    assert_eq!(colormap_sidedefs(&level), expected.into());
}

#[test]
fn the_planes_of_deep_water_part_those_on_both_sides() {
    let mut level = level(CompatLevel::Boom, &[ROOM_B]);
    level.set_test_line_flags(WEST_DOOR_LINE, TWO_SIDED);
    let water = level.sector_mut(level.sector_id(ROOM_B).unwrap()).unwrap();
    (water.floor_height, water.ceiling_height) = (40., 100.);
    let body = |x, feet_z, height| SightBody {
        position: MapPoint { x, y: 0. },
        feet_z,
        height,
    };
    for (low, high, sees) in [
        // Below the surface, and above it or partly so.
        ((0., 40.), (40., 56.), false),
        ((0., 40.), (39., 56.), true),
        ((0., 41.), (40., 56.), true),
        ((0., 40.), (0., 40.), true),
        // Below the upper plane, and above it. The heights differ, so each
        // body has to count with its own.
        ((44., 56.), (100., 16.), false),
        ((44., 57.), (100., 16.), true),
        ((44., 56.), (99., 16.), true),
    ] {
        let low = body(-60., low.0, low.1);
        for x in [-100., 8.] {
            let high = body(x, high.0, high.1);
            assert_eq!(level.check_sight(low, high), sees, "{low:?} {high:?}");
            assert_eq!(level.check_sight(high, low), sees, "{high:?} {low:?}");
        }
    }
}
