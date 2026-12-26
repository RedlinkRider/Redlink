use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::MapPoint;
use crate::movers::tests::{DOOR, ROOM_A, ROOM_B, corridor, p};

/// The sector type that lets friction work.
const FRICTION_BIT: i32 = 0x100;
const MUD: f64 = 60.0;
const ICE: f64 = 150.0;

/// An open corridor whose west room and door sector have the friction of a
/// line of each length.
fn level(
    compat: CompatLevel,
    [west, door]: [f64; 2],
    sector_type: i32,
) -> RuntimeLevel {
    let line = |y, length| (p(0., y), p(length, y), Some(ROOM_A), None, 0);
    let lines = [line(500., west), line(600., door)];
    let mut level = corridor(128., p(-60., 0.), &lines);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    for (line, sector, tag) in [(10, ROOM_A, 7), (11, DOOR, 8)] {
        level.set_test_line_special(line, 223);
        level.set_test_line_tag(line, tag);
        level.set_test_sector_tag(sector, tag);
        level.set_test_sector_light(sector, 255, sector_type);
    }
    level.set_test_start();
    level
}

fn under(level: &RuntimeLevel, position: MapPoint, feet_z: f64) -> Friction {
    level.friction_under(PositionQueryInput::player(position, feet_z))
}

/// Numbers worked out by hand from `P_SpawnFriction`.
#[test]
fn a_line_sets_friction_by_its_length() {
    for (length, kept, thrust) in [
        (0, 53248, 32),
        (50, 56319, 32),
        (96, 59146, 236),
        (100, 59391, 255),
        (101, 59453, 2028),
        (150, 62463, 1048),
        (200, 65535, 47),
        (300, 65536, 32),
    ] {
        let friction = Friction::of_length(length);
        assert_eq!(friction, Friction { kept, thrust }, "length {length}");
        assert_eq!(friction.is_ice(), length > 100);
    }
    assert_eq!(Friction::NORMAL.kept(), 0.90625);
    assert_eq!(Friction::NORMAL.thrust([5., 5.]), 1.);
}

#[test]
fn footing_in_mud_improves_with_speed_and_never_on_ice() {
    let mud = Friction::of_length(96);
    let still = 236. / 2048.;
    for (speed, times) in
        [(0., 1.), (0.22, 1.), (0.23, 2.), (0.46, 4.), (0.92, 8.), (5., 8.)]
    {
        assert_eq!(mud.thrust([-speed, 0.]), times * still, "speed {speed}");
    }
    let ice = Friction::of_length(150);
    assert_eq!(ice.thrust([5., 0.]), ice.thrust([0., 0.]));
}

#[test]
fn monsters_take_shorter_steps_in_mud_and_never_none() {
    let mud = Friction::of_length(96);
    assert_eq!(mud.walking_step(8, [0.; 2]), 4.);
    assert_eq!(mud.walking_step(8, [5., 0.]), 7.);
    assert_eq!(mud.walking_step(1, [0.; 2]), 1.);
    assert_eq!(Friction::of_length(150).walking_step(8, [0.; 2]), 8.);
}

#[test]
fn friction_works_on_the_floor_of_an_enabled_sector() {
    let mud = Friction::of_length(MUD as i32);
    let ice = Friction::of_length(ICE as i32);
    let map = level(CompatLevel::Boom, [ICE, MUD], FRICTION_BIT);
    assert_eq!(under(&map, p(-60., 0.), 0.), ice);
    assert_eq!(under(&map, p(-60., 0.), 1.), Friction::NORMAL);
    // Mud counts first where a body stands on both, in either order.
    assert_eq!(under(&map, p(-8., 0.), 0.), mud);
    let map = level(CompatLevel::Boom, [MUD, ICE], FRICTION_BIT);
    assert_eq!(under(&map, p(-8., 0.), 0.), mud);

    let off = level(CompatLevel::Boom, [ICE, MUD], 0);
    assert_eq!(under(&off, p(-60., 0.), 0.), Friction::NORMAL);
    let doom = level(CompatLevel::Doom19, [ICE, MUD], FRICTION_BIT);
    assert_eq!(under(&doom, p(-60., 0.), 0.), Friction::NORMAL);
}

#[test]
fn a_floor_has_its_friction_all_through_deep_water() {
    let line =
        |y, length, front| (p(0., y), p(length, y), Some(front), None, 0);
    let lines = [line(500., ICE, ROOM_A), line(600., 8., ROOM_B)];
    let mut map = corridor(128., p(-60., 0.), &lines);
    map.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    for (line, special) in [(10, 223), (11, 242)] {
        map.set_test_line_special(line, special);
        map.set_test_line_tag(line, 7);
    }
    map.set_test_sector_tag(ROOM_A, 7);
    map.set_test_sector_light(ROOM_A, 255, FRICTION_BIT);
    map.set_test_start();
    let water = map.sector_id(ROOM_B).unwrap();
    map.sector_mut(water).unwrap().floor_height = 40.;
    assert!(under(&map, p(-60., 0.), 40.).is_ice());
    assert_eq!(under(&map, p(-60., 0.), 41.), Friction::NORMAL);
}

#[test]
fn a_new_sector_type_turns_friction_on_and_off() {
    let mut map = level(CompatLevel::Boom, [ICE, MUD], 0);
    map.set_test_sector_light(ROOM_A, 255, FRICTION_BIT);
    assert!(under(&map, p(-60., 0.), 0.).is_ice());
    map.set_test_sector_light(ROOM_A, 255, 0);
    assert!(!under(&map, p(-60., 0.), 0.).is_ice());
}

#[test]
fn a_hard_hit_turns_a_player_away_from_a_wall_with_half_the_speed() {
    let (north, slanted) = ([0., 64.], [-90., 90.]);
    assert_eq!(player_bounce([10., 4.], north), Some([-5., 2.]));
    assert_eq!(player_bounce([4., 10.], north), None);
    assert_eq!(player_bounce([4., 0.], north), None);
    let [x, y] = player_bounce([10., 2.], slanted).unwrap();
    assert!((x + 1.).abs() < 1e-9 && (y + 5.).abs() < 1e-9, "{x} {y}");
}

#[test]
fn a_wall_halves_only_the_part_of_a_body_s_momentum_into_it() {
    assert_eq!(body_bounce([10., 4.], [0., 64.]), [-5., 4.]);
    assert_eq!(body_bounce([1., 0.], [0., -64.]), [-0.5, 0.]);
    assert_eq!(body_bounce([3., 4.], [0., 0.]), [-1.5, -2.]);
}
