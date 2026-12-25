//! Generalized ceilings and crushers.

use super::*;
use crate::LineCrossing;
use redlink_definitions::{LumpName, SoundEffect};

const CEILING: i32 = 0x4000;
const WALK_MANY: i32 = 1;
const PUSH_MANY: i32 = 7;
const UP: i32 = 0x40;
const NEIGHBOUR_MODEL: i32 = 0x20;
const HIGHEST_CEILING: i32 = 0;
const LOWEST_CEILING: i32 = 1 << 7;
const NEXT_CEILING: i32 = 2 << 7;
const HIGHEST_FLOOR: i32 = 3 << 7;
const FLOOR: i32 = 4 << 7;
const UPPER_TEXTURE: i32 = 5 << 7;
const BY_24: i32 = 6 << 7;
const BY_32: i32 = 7 << 7;
const CLEAR_TYPE: i32 = 1 << 10;
const KEEP_TYPE: i32 = 2 << 10;
const COPY_TYPE: i32 = 3 << 10;
const CRUSH: i32 = 0x1000;
/// Damage 10, as Boom numbers it.
const DAMAGE: i32 = 2 << 5;
const SECRET: i32 = 0x80;

/// The corridor under Boom rules, with ceilings at 100 in the door sector,
/// 128 in room A and 96 in room B, whose floor is at 24.
fn stepped_corridor(special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(100., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    let room_b = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(room_b).unwrap().floor_height = 24.;
    let door = level.sector_id(DOOR).unwrap();
    level.sector_mut(door).unwrap().upper_texture_height = Some(16);
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(WEST_WALL, 5);
    level.set_test_line_special(WEST_WALL, CEILING | special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn walk(level: &mut RuntimeLevel, movers: &mut SectorMovers) {
    let crossing = LineCrossing { line: WEST_WALL, from_front: true };
    movers.cross_line(level, crossing);
}

fn ceiling(level: &RuntimeLevel) -> f64 {
    level.sectors().nth(DOOR).unwrap().ceiling_height
}

#[test]
fn ceilings_reach_every_target_in_both_directions() {
    for (target, up, down) in [
        (HIGHEST_CEILING, 128., 128.),
        (LOWEST_CEILING, 96., 96.),
        (NEXT_CEILING, 128., 96.),
        (HIGHEST_FLOOR, 24., 24.),
        (FLOOR, 0., 0.),
        (UPPER_TEXTURE, 116., 84.),
        (BY_24, 124., 76.),
        (BY_32, 132., 68.),
    ] {
        for (direction, destination) in [(UP, up), (0, down)] {
            let special = WALK_MANY | target | direction;
            let (mut level, mut movers) = stepped_corridor(special);
            assert!(movable_sectors(&level).contains(&DOOR));
            walk(&mut level, &mut movers);
            run_steps(&mut movers, &mut level, None, 110);
            assert_eq!(ceiling(&level), destination, "{special:#x}");
            assert_eq!(movers.active_count(), 0);
        }
    }
}

#[test]
fn each_speed_doubles_the_one_before() {
    for (speed, travel) in [(0, 1.), (1, 2.), (2, 4.), (3, 8.)] {
        let special = WALK_MANY | BY_32 | (speed << 3);
        let (mut level, mut movers) = stepped_corridor(special);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(ceiling(&level), 100. - travel);
    }
}

#[test]
fn a_push_line_moves_the_ceiling_behind_it() {
    let (mut level, mut movers) = stepped_corridor(0);
    level.set_test_line_special(WEST_WALL, 0);
    level.set_test_line_special(WEST_DOOR_LINE, CEILING | PUSH_MANY | BY_24);
    assert_eq!(movable_sectors(&level), [DOOR].into());
    let body = PlayerBody::spawn(&level).unwrap();
    let outcome = movers.use_line_from_front(&mut level, WEST_DOOR_LINE, &body);
    assert_eq!(
        outcome,
        UseOutcome::CeilingsStarted { line: WEST_DOOR_LINE, count: 1 }
    );
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(ceiling(&level), 76.);
}

#[test]
fn a_change_takes_the_ceiling_flat_of_the_line_or_the_neighbour() {
    let [old, room_a, room_b] =
        ["OLD", "FLATA", "FLATB"].map(|name| LumpName::parse(name).ok());
    // Room A shares its ceiling with the target, room B its floor; the
    // walked line fronts on room A.
    for (special, flat, sector_type) in [
        (HIGHEST_CEILING | UP | COPY_TYPE, room_a, SECRET),
        (HIGHEST_CEILING | UP | KEEP_TYPE, room_a, DAMAGE),
        (HIGHEST_CEILING | UP | CLEAR_TYPE, room_a, 0),
        (LOWEST_CEILING | COPY_TYPE | NEIGHBOUR_MODEL, room_b, 0),
        (HIGHEST_FLOOR | KEEP_TYPE | NEIGHBOUR_MODEL, room_b, DAMAGE),
        // Nothing around is at 68, so nothing changes.
        (BY_32 | COPY_TYPE | NEIGHBOUR_MODEL, old, DAMAGE),
    ] {
        let (mut level, mut movers) = stepped_corridor(WALK_MANY | special);
        for (index, flat, sector_type) in
            [(DOOR, old, DAMAGE), (ROOM_A, room_a, SECRET), (ROOM_B, room_b, 0)]
        {
            level.set_test_sector_light(index, 0, sector_type);
            let id = level.sector_id(index).unwrap();
            level.sector_mut(id).unwrap().ceiling_flat = flat;
        }
        assert_eq!(changing_ceiling_surfaces(&level), [DOOR].into());
        assert!(changing_floor_surfaces(&level).is_empty());
        walk(&mut level, &mut movers);
        assert_eq!(level.ceiling_flat(DOOR), old, "waits for the end");
        run_steps(&mut movers, &mut level, None, 100);
        let door = level.sectors().nth(DOOR).unwrap();
        assert_eq!(
            (door.ceiling_flat, door.special.raw),
            (flat, sector_type),
            "{special:#x}"
        );
        assert_eq!(door.floor_flat, None);
    }
}

/// A zombieman, 56 tall, in the door sector, whose floor is at `floor`.
fn stand_in_the_way(level: &mut RuntimeLevel, floor: f64) -> crate::ActorId {
    for (index, height) in [(DOOR, floor), (ROOM_B, 0.)] {
        let id = level.sector_id(index).unwrap();
        level.sector_mut(id).unwrap().floor_height = height;
    }
    let id = level.add_test_monster(p(8., 0.), 3004);
    level.set_actor_pose(id, p(8., 0.), floor);
    id
}

#[test]
fn only_a_crushing_ceiling_comes_down_on_a_body() {
    for (crush, soon, end) in [(0, 56., 56.), (CRUSH, 51., 0.)] {
        let (mut level, mut movers) =
            stepped_corridor(WALK_MANY | crush | FLOOR);
        let id = stand_in_the_way(&mut level, 0.);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 49);
        assert_eq!(ceiling(&level), soon);
        assert_eq!(level.actor(id).unwrap().health() < 20, crush != 0);
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(level.actor(id).unwrap().is_alive(), crush == 0);
        assert_eq!(ceiling(&level), end);
    }
}

#[test]
fn a_last_step_onto_a_body_is_taken_back() {
    const TURBO: i32 = 3 << 3;
    let (mut level, mut movers) =
        stepped_corridor(WALK_MANY | CRUSH | TURBO | LOWEST_CEILING);
    stand_in_the_way(&mut level, 10.);
    let room_b = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(room_b).unwrap().ceiling_height = 63.;
    walk(&mut level, &mut movers);
    // Four steps of 8 units leave room; the fifth would end at 63.
    run_steps(&mut movers, &mut level, None, 5);
    assert_eq!(ceiling(&level), 68.);
    assert_eq!(movers.active_count(), 0);
}

const CRUSHER: i32 = 0x2F80;

/// [`stepped_corridor`] with a crusher line.
fn crusher_corridor(special: i32) -> (RuntimeLevel, SectorMovers) {
    let (mut level, movers) = stepped_corridor(0);
    level.set_test_line_special(WEST_WALL, CRUSHER | special);
    (level, movers)
}

#[test]
fn crushers_go_down_and_up_at_four_speeds_and_slow_at_two() {
    for (speed, travel, slows) in
        [(0, 1., true), (1, 2., true), (2, 4., false), (3, 8., false)]
    {
        let (mut level, mut movers) = crusher_corridor(WALK_MANY | speed << 3);
        assert!(movable_sectors(&level).contains(&DOOR));
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(ceiling(&level), 100. - travel);
        // Down to 8 units above the floor and back.
        let steps = (92. / travel).ceil() as u32;
        run_steps(&mut movers, &mut level, None, steps - 1);
        assert_eq!(ceiling(&level), 8.);
        run_steps(&mut movers, &mut level, None, steps);
        assert_eq!(ceiling(&level), 100.);

        stand_in_the_way(&mut level, 0.);
        // One step into the body, and one more at the speed it then has.
        let to_body = (44. / travel).floor() as u32 + 1;
        run_steps(&mut movers, &mut level, None, to_body);
        let squeezing = ceiling(&level);
        run_steps(&mut movers, &mut level, None, 1);
        let step = if slows { 0.125 } else { travel };
        assert_eq!(squeezing - ceiling(&level), step, "speed {speed}");
    }
}

#[test]
fn a_silent_boom_crusher_makes_no_sound() {
    const SILENT: i32 = 0x40;
    const TURBO: i32 = 3 << 3;
    for (silent, sound) in [(0, Some(SoundEffect::StoneMove)), (SILENT, None)] {
        let (mut level, mut movers) =
            crusher_corridor(WALK_MANY | TURBO | silent);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 30);
        let mut effects: Vec<_> =
            level.take_sound_events().map(|event| event.effect).collect();
        effects.dedup();
        assert_eq!(effects, Vec::from_iter(sound));
    }
}

#[test]
fn restarting_a_stopped_crusher_uses_up_a_boom_line_but_starts_no_new_one() {
    const WALK_ONCE: i32 = 0;
    const STOP_CRUSHER: i32 = 74;
    let (mut level, mut movers) = crusher_corridor(WALK_MANY);
    walk(&mut level, &mut movers);
    level.set_test_line_special(WEST_WALL, STOP_CRUSHER);
    walk(&mut level, &mut movers);
    run_steps(&mut movers, &mut level, None, 5);
    assert_eq!(ceiling(&level), 100.);
    level.set_test_line_special(WEST_WALL, CRUSHER | WALK_ONCE);
    walk(&mut level, &mut movers);
    assert!(!level.line(WEST_WALL).unwrap().special.is_special());
    assert_eq!(movers.active_count(), 1);
    run_steps(&mut movers, &mut level, None, 5);
    assert_eq!(ceiling(&level), 95.);
}
