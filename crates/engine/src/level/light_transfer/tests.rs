use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::movers::tests::{DOOR, ROOM_A, ROOM_B, corridor, p};

const TAG: i32 = 7;

/// A corridor whose door sector gets light by `lines`, each a number and the
/// sector in front of it.
fn level(compat: CompatLevel, lines: &[(i32, usize)]) -> RuntimeLevel {
    let extra: Vec<_> = lines
        .iter()
        .map(|&(_, front)| (p(0., 500.), p(8., 500.), Some(front), None, 0))
        .collect();
    let mut level = corridor(128., p(-60., 0.), &extra);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    for (index, &(special, _)) in lines.iter().enumerate() {
        level.set_test_line_special(10 + index, special);
        level.set_test_line_tag(10 + index, TAG);
    }
    level.set_test_sector_tag(DOOR, TAG);
    for (sector, light) in [(ROOM_A, 100), (DOOR, 160), (ROOM_B, 255)] {
        level.set_test_sector_light(sector, light, 0);
    }
    level.set_test_start();
    level
}

fn on_bodies(level: &RuntimeLevel, sector: usize) -> i32 {
    let sector = level.sector_id(sector).unwrap();
    let light_of = |id| Some(level.sector(id)?.light_level);
    level.light_on_bodies(sector, light_of).unwrap()
}

#[test]
fn lines_213_and_261_light_the_tagged_sectors_from_their_front() {
    let level = level(CompatLevel::Boom, &[(213, ROOM_A), (261, ROOM_B)]);
    let id = |sector| level.sector_id(sector);
    let light = BorrowedLight { floor: id(ROOM_A), ceiling: id(ROOM_B) };
    assert!(level.borrowed_lights().eq([(id(DOOR).unwrap(), light)]));
}

#[test]
fn bodies_are_lit_halfway_between_floor_and_ceiling() {
    let both = level(CompatLevel::Boom, &[(213, ROOM_A), (261, ROOM_B)]);
    assert_eq!(on_bodies(&both, DOOR), 177);
    assert_eq!(on_bodies(&both, ROOM_A), 100);
    let floor = level(CompatLevel::Boom, &[(213, ROOM_A)]);
    assert_eq!(on_bodies(&floor, DOOR), 130);
}

#[test]
fn the_last_line_counts_and_doom_has_none() {
    let lines = [(213, ROOM_A), (213, ROOM_B)];
    let boom = level(CompatLevel::Boom, &lines);
    let (_, light) = boom.borrowed_lights().next().unwrap();
    assert_eq!(light.floor, boom.sector_id(ROOM_B));
    assert_eq!(light.ceiling, None);
    let doom = level(CompatLevel::Doom19, &lines);
    assert_eq!(doom.borrowed_lights().count(), 0);
}
