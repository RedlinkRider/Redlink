use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{ActorId, MapPoint};
use crate::movers::tests::{DOOR, ROOM_A, ROOM_B, corridor};

const ZOMBIEMAN: u16 = 3004;
const CACODEMON: u16 = 3005;
/// The line that scrolls, from (-320, 0) by (32, 64), and one more wall.
const LINE: usize = 10;
const WALL: usize = 11;
const TAG: i32 = 7;
/// One texel or unit per tic east, two north.
const SPEED: [f64; 2] = [1.0, 2.0];

fn p(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// Two rooms and a door between them, all open, with `special` on a line
/// before room A that has the tag of room B.
fn level(special: i32) -> RuntimeLevel {
    level_with(special, p(-60., 0.), p(-288., 64.))
}

/// The same with the player at `start` and the line ending at `end`.
fn level_with(special: i32, start: MapPoint, end: MapPoint) -> RuntimeLevel {
    let lines = [
        (p(-320., 0.), end, Some(ROOM_A), None, 0),
        (p(-320., 100.), p(-220., 100.), Some(ROOM_A), None, 0),
    ];
    let mut level = corridor(128., start, &lines);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_line_special(LINE, special);
    level.set_test_line_tag(LINE, TAG);
    level.set_test_line_sidedef(LINE, 20, [3, -4]);
    level.set_test_sector_tag(ROOM_B, TAG);
    level
}

fn run(scrollers: &mut Scrollers, level: &mut RuntimeLevel, tics: u32) {
    for _ in 0..tics {
        scrollers.step(level, None, SimulationRate::DEFAULT);
    }
}

fn offsets(scrollers: &Scrollers) -> Vec<(ScrolledSurface, [f64; 2])> {
    scrollers.offsets(1.0).collect()
}

fn move_control(level: &mut RuntimeLevel, floor: f64, ceiling: f64) {
    let sector = level.sector_id(ROOM_A).unwrap();
    let sector = level.sector_mut(sector).unwrap();
    sector.floor_height += floor;
    sector.ceiling_height += ceiling;
}

fn momentum(level: &RuntimeLevel, id: ActorId) -> [f64; 2] {
    let [x, y, _] = level.actor(id).unwrap().momentum;
    [x, y]
}

#[test]
fn a_wall_scrolls_by_one_texel_or_by_its_offsets() {
    for (special, each_tic) in
        [(48, [1., 0.]), (85, [-1., 0.]), (255, [-3., -4.])]
    {
        for steps_per_tic in [1, 2, 4] {
            let mut level = level(special);
            let hz = 35.0 * f64::from(steps_per_tic);
            let rate = SimulationRate::new(hz).unwrap();
            let mut scrollers = Scrollers::new(&level);
            for _ in 0..10 * steps_per_tic {
                scrollers.step(&mut level, None, rate);
            }
            let expected = each_tic.map(|texels| texels * 10.);
            let [(surface, moved)] = offsets(&scrollers)[..] else {
                panic!("one side scrolls");
            };
            assert_eq!(surface, ScrolledSurface::Side(20));
            assert!((moved[0] - expected[0]).abs() < 1e-9, "{special}");
            assert!((moved[1] - expected[1]).abs() < 1e-9, "{special}");
        }
    }
}

#[test]
fn a_flat_scrolls_the_way_its_line_points() {
    let sector = level(0).sector_id(ROOM_B).unwrap();
    let ceiling = ScrolledSurface::Ceiling(sector);
    let floor = ScrolledSurface::Floor(sector);
    // Texture rows count southward, so both signs differ.
    let moved = [-10., 20.];
    for (special, expected) in [
        (250, vec![(ceiling, moved)]),
        (251, vec![(floor, moved)]),
        (252, vec![]),
        (253, vec![(floor, moved)]),
    ] {
        let mut level = level(special);
        let mut scrollers = Scrollers::new(&level);
        run(&mut scrollers, &mut level, 10);
        assert_eq!(offsets(&scrollers), expected, "{special}");
    }
}

#[test]
fn a_line_scrolls_other_walls_along_and_up_them() {
    let mut level = level(254);
    level.set_test_line_sidedef(WALL, 21, [0; 2]);
    level.set_test_line_tag(WALL, TAG);
    let mut scrollers = Scrollers::new(&level);
    run(&mut scrollers, &mut level, 10);
    // The wall runs east: one texel along it and two into it. The line
    // itself has the tag too and stays.
    let expected = (ScrolledSurface::Side(21), [-10., 20.]);
    assert_eq!(offsets(&scrollers), [expected]);
}

#[test]
fn mbf21_scrolls_other_walls_by_an_eighth_of_the_line_s_offsets() {
    // The control sector's floor rises by 8 before the last of three tics.
    for (special, moved) in
        [(1024, [-9., -12.]), (1025, [-24., -32.]), (1026, [-24., -32.])]
    {
        let mut level = level(special);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            CompatLevel::Mbf21,
        ));
        // The offsets of the scrolled wall do not count.
        level.set_test_line_sidedef(WALL, 21, [50, 60]);
        level.set_test_line_tag(WALL, TAG);
        level.set_test_line_sidedef(LINE, 20, [24, -32]);
        let mut scrollers = Scrollers::new(&level);
        run(&mut scrollers, &mut level, 2);
        move_control(&mut level, 8., 0.);
        run(&mut scrollers, &mut level, 1);
        let expected = (ScrolledSurface::Side(21), moved);
        assert_eq!(offsets(&scrollers), [expected], "{special}");
    }
}

/// ID24's lines, on both sides of a wall: how far each has moved after two tics,
/// the control sector's rise by 8, and one more.
#[test]
fn id24_scrolls_the_back_side_the_same_way_across_the_map() {
    for (special, scrolled, [x, y]) in [
        (2082, LINE, [3., 0.]),
        (2083, LINE, [-3., 0.]),
        (2084, WALL, [-9., -12.]),
        (2085, WALL, [-24., -32.]),
        (2086, WALL, [-24., -32.]),
    ] {
        let mut level = level(special);
        for compat in [CompatLevel::Mbf, CompatLevel::Mbf21] {
            level.set_test_profile(CompatibilityProfile::new(
                GameFamily::Doom,
                compat,
            ));
            level.set_test_line_special(LINE, special);
            level.set_test_line_sidedef(LINE, 20, [24, -32]);
            level.set_test_line_back_sidedef(LINE, 30);
            level.set_test_line_sidedef(WALL, 21, [0, 0]);
            level.set_test_line_back_sidedef(WALL, 31);
            level.set_test_line_tag(WALL, TAG);
            let mut scrollers = Scrollers::new(&level);
            run(&mut scrollers, &mut level, 2);
            move_control(&mut level, 8., 0.);
            run(&mut scrollers, &mut level, 1);
            let side = |side| ScrolledSurface::Side(10 + scrolled + side);
            let expected = [(side(0), [x, y]), (side(10), [-x, y])];
            let expected: &[_] =
                if compat == CompatLevel::Mbf { &[] } else { &expected };
            assert_eq!(offsets(&scrollers), expected, "{special}");
        }
    }
}

#[test]
fn a_displacement_scroller_follows_its_control_sector() {
    let mut level = level(246);
    let mut scrollers = Scrollers::new(&level);
    run(&mut scrollers, &mut level, 5);
    assert_eq!(offsets(&scrollers)[0].1, [0., 0.]);
    // Floor and ceiling count together, and moving back scrolls back.
    move_control(&mut level, 3., 1.);
    run(&mut scrollers, &mut level, 5);
    assert_eq!(offsets(&scrollers)[0].1, [-4., 8.]);
    move_control(&mut level, -3., -1.);
    run(&mut scrollers, &mut level, 1);
    assert_eq!(offsets(&scrollers)[0].1, [0., 0.]);
}

#[test]
fn an_accelerative_scroller_keeps_the_speed_its_control_gave() {
    let mut level = level(215);
    let mut scrollers = Scrollers::new(&level);
    run(&mut scrollers, &mut level, 5);
    assert_eq!(offsets(&scrollers)[0].1, [0., 0.]);
    move_control(&mut level, 2., 0.);
    run(&mut scrollers, &mut level, 5);
    assert_eq!(offsets(&scrollers)[0].1, [-10., 20.]);
    move_control(&mut level, -2., 0.);
    run(&mut scrollers, &mut level, 5);
    assert_eq!(offsets(&scrollers)[0].1, [-10., 20.]);
}

#[test]
fn offsets_are_drawn_between_the_last_two_steps() {
    let mut level = level(48);
    let mut scrollers = Scrollers::new(&level);
    run(&mut scrollers, &mut level, 3);
    let (_, [x, y]) = scrollers.offsets(0.25).next().unwrap();
    assert_eq!([x, y], [2.25, 0.]);
}

#[test]
fn a_floor_carries_what_stands_on_it() {
    for special in [252, 253] {
        let mut level = level(special);
        let on_it = level.add_test_monster(p(80., 0.), ZOMBIEMAN);
        let beside = level.add_test_monster(p(-80., 0.), ZOMBIEMAN);
        let flying = level.add_test_monster(p(110., 0.), CACODEMON);
        let mut scrollers = Scrollers::new(&level);
        run(&mut scrollers, &mut level, 1);
        assert_eq!(momentum(&level, on_it), SPEED.map(|v| v * 0.09375));
        assert_eq!(momentum(&level, beside), [0.; 2]);
        assert_eq!(momentum(&level, flying), [0.; 2]);
    }
}

#[test]
fn a_carried_body_ends_up_as_fast_as_the_floor_scrolls() {
    // One unit per tic, straight east along room B.
    let mut level = level_with(252, p(-60., 0.), p(-288., 0.));
    let id = level.add_test_monster(p(40., 0.), ZOMBIEMAN);
    let mut scrollers = Scrollers::new(&level);
    for _ in 0..60 {
        level.step_actors(None);
        run(&mut scrollers, &mut level, 1);
    }
    let before = level.actor(id).unwrap().position().x;
    level.step_actors(None);
    let speed = level.actor(id).unwrap().position().x - before;
    assert!((speed - 1.).abs() < 0.01, "{speed}");
}

#[test]
fn a_floor_carries_bodies_that_reach_into_it_but_none_above_it() {
    let mut level = level(252);
    // Its middle is in the door sector, 6 units before room B.
    let reaching = level.add_test_monster(p(10., 0.), ZOMBIEMAN);
    let falling = level.add_test_monster(p(80., 0.), ZOMBIEMAN);
    level.actor_mut(falling).unwrap().feet_z = 8.;
    let mut scrollers = Scrollers::new(&level);
    run(&mut scrollers, &mut level, 1);
    assert_ne!(momentum(&level, reaching), [0.; 2]);
    assert_eq!(momentum(&level, falling), [0.; 2]);
}

#[test]
fn every_floor_a_body_reaches_into_carries_it() {
    let mut level = level_with(252, p(10., 0.), p(-288., 64.));
    level.set_test_sector_tag(DOOR, TAG);
    let mut player = PlayerBody::spawn(&level).unwrap();
    let on_both = level.add_test_monster(p(10., 0.), ZOMBIEMAN);
    let on_one = level.add_test_monster(p(80., 0.), ZOMBIEMAN);
    let mut scrollers = Scrollers::new(&level);
    for step in 1..3 {
        scrollers.step(&mut level, Some(&mut player), SimulationRate::DEFAULT);
        let once = SPEED.map(|v| v * 0.09375 * f64::from(step));
        let moved = player.momentum();
        assert_eq!([moved.x, moved.y], once.map(|v| v * 2.));
        assert_eq!(momentum(&level, on_both), once.map(|v| v * 2.));
        assert_eq!(momentum(&level, on_one), once);
    }
}

#[test]
fn a_floor_carries_corpses_and_what_they_dropped() {
    // One unit per tic, straight east along room B.
    let mut level = level_with(252, p(-60., 0.), p(-288., 0.));
    let id = level.add_test_monster(p(40., 0.), ZOMBIEMAN);
    level.damage_actor(id, 20, None);
    let mut scrollers = Scrollers::new(&level);
    for _ in 0..30 {
        level.step_actors(None);
        run(&mut scrollers, &mut level, 1);
    }
    assert_eq!(level.actors().count(), 2);
    assert_eq!(level.actors().filter(|actor| actor.is_dropped()).count(), 1);
    for actor in level.actors() {
        assert!(actor.position().x > 55.0, "{:?}", actor.type_id());
    }
}

#[test]
fn a_floor_carries_the_player_unless_clipping_is_off() {
    let mut level = level_with(252, p(80., 0.), p(-288., 64.));
    let mut player = PlayerBody::spawn(&level).unwrap();
    let mut scrollers = Scrollers::new(&level);
    scrollers.step(&mut level, Some(&mut player), SimulationRate::DEFAULT);
    let carried = player.momentum();
    assert!((carried.x - SPEED[0] * 0.09375).abs() < 1e-9);
    assert!((carried.y - SPEED[1] * 0.09375).abs() < 1e-9);

    let mut player = PlayerBody::spawn(&level).unwrap();
    player.toggle_no_clipping();
    scrollers.step(&mut level, Some(&mut player), SimulationRate::DEFAULT);
    let still = player.momentum();
    assert_eq!([still.x, still.y], [0.; 2]);
}

#[test]
fn deep_water_carries_what_swims_or_flies_below_its_surface() {
    const SURFACE: f64 = 40.;
    let mut level = level(252);
    // The second line gives room B the planes of room A.
    level.set_test_line_special(LINE + 1, 242);
    level.set_test_line_tag(LINE + 1, TAG);
    level.set_test_start();
    move_control(&mut level, SURFACE, 0.);
    for (feet_z, carried) in [(SURFACE - 1., true), (SURFACE, false)] {
        for kind in [ZOMBIEMAN, CACODEMON] {
            let id = level.add_test_monster(p(100., 0.), kind);
            level.actor_mut(id).unwrap().feet_z = feet_z;
            run(&mut Scrollers::new(&level), &mut level, 1);
            assert_eq!(momentum(&level, id) != [0.; 2], carried, "{kind}");
        }
    }
}

#[test]
fn only_doom_s_own_line_scrolls_under_its_rules() {
    for (special, scrolling) in [(48, 1), (85, 0), (253, 0), (255, 0)] {
        let mut level = level(special);
        level.set_test_profile(CompatibilityProfile::DEFAULT);
        let scrollers = Scrollers::new(&level);
        assert_eq!(offsets(&scrollers).len(), scrolling, "{special}");
    }
}

#[test]
fn what_can_scroll_is_what_the_offsets_name() {
    let mut level = level(0);
    assert!(crate::scrolling_surfaces(&level).is_empty());

    let sector = level.sector_id(ROOM_B).unwrap();
    for (special, surface) in [
        (48, ScrolledSurface::Side(20)),
        (250, ScrolledSurface::Ceiling(sector)),
        (251, ScrolledSurface::Floor(sector)),
    ] {
        level.set_test_line_special(LINE, special);
        assert_eq!(crate::scrolling_surfaces(&level), [surface].into());
    }
    // It carries, and the floor itself stands still.
    level.set_test_line_special(LINE, 252);
    assert!(crate::scrolling_surfaces(&level).is_empty());
}
