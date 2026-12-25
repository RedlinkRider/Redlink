//! Generalized floors.

use super::*;
use crate::LineCrossing;
use redlink_definitions::LumpName;

const FLOOR: i32 = 0x6000;
const WALK_MANY: i32 = 1;
const PUSH_MANY: i32 = 7;
const UP: i32 = 0x40;
const NEIGHBOUR_MODEL: i32 = 0x20;
const HIGHEST_FLOOR: i32 = 0;
const LOWEST_FLOOR: i32 = 1 << 7;
const NEXT_FLOOR: i32 = 2 << 7;
const LOWEST_CEILING: i32 = 3 << 7;
const CEILING: i32 = 4 << 7;
const LOWER_TEXTURE: i32 = 5 << 7;
const BY_24: i32 = 6 << 7;
const BY_32: i32 = 7 << 7;
const CLEAR_TYPE: i32 = 1 << 10;
const KEEP_TYPE: i32 = 2 << 10;
const COPY_TYPE: i32 = 3 << 10;
/// Damage 10, as Boom numbers it.
const DAMAGE: i32 = 2 << 5;
const SECRET: i32 = 0x80;

/// The corridor under Boom rules, with floors at 40 in the door sector, 16
/// in room A and 64 in room B, whose ceiling is at 96.
fn stepped_corridor(special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(128., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    for (index, floor) in [(DOOR, 40.), (ROOM_A, 16.), (ROOM_B, 64.)] {
        let id = level.sector_id(index).unwrap();
        level.sector_mut(id).unwrap().floor_height = floor;
    }
    let door = level.sector_id(DOOR).unwrap();
    level.sector_mut(door).unwrap().lower_texture_height = Some(8);
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(WEST_WALL, 5);
    level.set_test_line_special(WEST_WALL, FLOOR | special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn walk(level: &mut RuntimeLevel, movers: &mut SectorMovers) {
    let crossing = LineCrossing { line: WEST_WALL, from_front: true };
    movers.cross_line(level, crossing);
}

fn floor(level: &RuntimeLevel) -> f64 {
    level.sectors().nth(DOOR).unwrap().floor_height
}

#[test]
fn floors_reach_every_target_in_both_directions() {
    for (target, up, down) in [
        (HIGHEST_FLOOR, 64., 64.),
        (LOWEST_FLOOR, 16., 16.),
        (NEXT_FLOOR, 64., 16.),
        (LOWEST_CEILING, 96., 96.),
        (CEILING, 128., 128.),
        (LOWER_TEXTURE, 48., 32.),
        (BY_24, 64., 16.),
        (BY_32, 72., 8.),
    ] {
        for (direction, destination) in [(UP, up), (0, down)] {
            let special = WALK_MANY | target | direction;
            let (mut level, mut movers) = stepped_corridor(special);
            assert!(movable_sectors(&level).contains(&DOOR));
            walk(&mut level, &mut movers);
            run_steps(&mut movers, &mut level, None, 100);
            assert_eq!(floor(&level), destination, "{special:#x}");
            assert_eq!(movers.active_count(), 0);
        }
    }
}

#[test]
fn a_target_the_wrong_way_is_reached_at_once() {
    let (mut level, mut movers) = stepped_corridor(WALK_MANY | HIGHEST_FLOOR);
    walk(&mut level, &mut movers);
    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!(floor(&level), 64.);
}

#[test]
fn each_speed_doubles_the_one_before() {
    for (speed, travel) in [(0, 1.), (1, 2.), (2, 4.), (3, 8.)] {
        let special = WALK_MANY | BY_32 | UP | (speed << 3);
        let (mut level, mut movers) = stepped_corridor(special);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(floor(&level), 40. + travel);
    }
}

#[test]
fn a_push_line_moves_the_sector_behind_it() {
    let (mut level, mut movers) = stepped_corridor(0);
    level.set_test_line_special(WEST_WALL, 0);
    level.set_test_line_special(WEST_DOOR_LINE, FLOOR | PUSH_MANY | BY_24);
    assert_eq!(movable_sectors(&level), [DOOR].into());
    let body = PlayerBody::spawn(&level).unwrap();
    let outcome = movers.use_line_from_front(&mut level, WEST_DOOR_LINE, &body);
    assert_eq!(
        outcome,
        UseOutcome::FloorsStarted { line: WEST_DOOR_LINE, count: 1 }
    );
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(floor(&level), 16.);
}

#[test]
fn a_change_takes_its_surface_from_the_line_or_the_neighbour_at_the_end() {
    let [old, room_a, room_b] =
        ["OLD", "FLATA", "FLATB"].map(|name| LumpName::parse(name).ok());
    // Down to room A's height; the walked line fronts on room B.
    for (change, flat, special) in [
        (COPY_TYPE, room_b, SECRET),
        (KEEP_TYPE, room_b, DAMAGE),
        (CLEAR_TYPE, room_b, 0),
        (COPY_TYPE | NEIGHBOUR_MODEL, room_a, 0),
        (KEEP_TYPE | NEIGHBOUR_MODEL, room_a, DAMAGE),
        // Nothing around is at 8, so nothing changes.
        (COPY_TYPE | NEIGHBOUR_MODEL | BY_32, old, DAMAGE),
    ] {
        // BY_32 holds every bit of the target field.
        let target = if change & BY_32 == 0 { LOWEST_FLOOR } else { 0 };
        let (mut level, mut movers) =
            stepped_corridor(WALK_MANY | target | change);
        for (index, flat, special) in
            [(DOOR, old, DAMAGE), (ROOM_A, room_a, 0), (ROOM_B, room_b, SECRET)]
        {
            level.set_test_sector_light(index, 0, special);
            let id = level.sector_id(index).unwrap();
            level.sector_mut(id).unwrap().floor_flat = flat;
        }
        const ROOM_B_LINE: usize = 9;
        level.set_test_line_special(
            ROOM_B_LINE,
            FLOOR | WALK_MANY | target | change,
        );
        level.set_test_line_tag(ROOM_B_LINE, 5);
        assert_eq!(changing_floor_surfaces(&level), [DOOR].into());
        movers.cross_line(
            &mut level,
            LineCrossing { line: ROOM_B_LINE, from_front: true },
        );
        let door = level.sectors().next().unwrap();
        assert_eq!(door.floor_flat, old, "the change waits for the end");
        run_steps(&mut movers, &mut level, None, 100);
        let door = level.sectors().next().unwrap();
        assert_eq!((door.floor_flat, door.special.raw), (flat, special));
    }
}

#[test]
fn a_boom_floor_stops_at_its_ceiling_and_a_classic_one_does_not() {
    const RAISE_BY_24: i32 = 92;
    for (rules, destination) in
        [(CompatLevel::Boom, 50.), (CompatLevel::Doom19, 64.)]
    {
        let (mut level, mut movers) = stepped_corridor(0);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.set_test_line_special(WEST_WALL, RAISE_BY_24);
        let door = level.sector_id(DOOR).unwrap();
        level.sector_mut(door).unwrap().ceiling_height = 50.;
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 60);
        assert_eq!(floor(&level), destination);
        assert_eq!(movers.active_count(), 0);
    }
}

#[test]
fn a_crushing_boom_floor_holds_at_the_body_it_damages() {
    const CRUSH: i32 = 0x1000;
    let (mut level, mut movers) =
        stepped_corridor(WALK_MANY | CRUSH | CEILING | UP);
    let room_b = level.sector_id(ROOM_B).unwrap();
    let room_b = level.sector_mut(room_b).unwrap();
    (room_b.floor_height, room_b.ceiling_height) = (16., 128.);
    let id = level.add_test_monster(p(8., 0.), 3004);
    level.set_actor_pose(id, p(8., 0.), 40.);
    walk(&mut level, &mut movers);
    // The zombieman, 56 tall, fits up to 72 and is dead two hits later.
    run_steps(&mut movers, &mut level, None, 36);
    assert_eq!(floor(&level), 72.);
    assert!(level.actor(id).unwrap().health() < 20);
    run_steps(&mut movers, &mut level, None, 100);
    assert!(!level.actor(id).unwrap().is_alive());
    assert_eq!(floor(&level), 128.);
}
