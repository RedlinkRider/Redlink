use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{SkillLevel, TWO_SIDED};
use crate::movers::tests::{ROOM_A, ROOM_B, corridor, p};

const PLAYER_ONE: u16 = 1;
const ZOMBIEMAN: u16 = 3004;
/// The line that pushes, 64 units east and 128 north, and the push of it.
const LINE: usize = 10;
const PUSH: [f64; 2] = [0.5, 1.0];
const TAG: i32 = 7;
/// The sector type that lets pushers work.
const PUSHER_BIT: i32 = 0x200;
const WIND: i32 = 224;
const CURRENT: i32 = 225;
const POINT: i32 = 226;
/// Where the pushing or pulling thing stands in room A.
const SOURCE: MapPoint = MapPoint { x: -100.0, y: 0.0 };
/// Forty units east of it.
const START: MapPoint = MapPoint { x: -60.0, y: 0.0 };

/// Two rooms and the door between them, all open, with `special` on a line
/// that has the tag of room A, where the player starts.
fn level(special: i32, compat: CompatLevel) -> RuntimeLevel {
    level_with(special, compat, p(-256., 128.))
}

fn level_with(
    special: i32,
    compat: CompatLevel,
    end: MapPoint,
) -> RuntimeLevel {
    let lines = [(p(-320., 0.), end, Some(ROOM_A), None, 0)];
    let mut level = corridor(128., START, &lines);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    level.set_test_line_special(LINE, special);
    level.set_test_line_tag(LINE, TAG);
    level.set_test_sector_tag(ROOM_A, TAG);
    level.set_test_sector_light(ROOM_A, 255, PUSHER_BIT);
    level
}

/// A level with a line 226 that is 40 units long, so it reaches 80 units, and
/// a thing numbered `thing`.
fn point_level(thing: u16) -> RuntimeLevel {
    let mut level = level_with(POINT, CompatLevel::Boom, p(-280., 0.));
    level.add_test_thing(SOURCE, 0.0, thing, ROOM_A);
    level
}

fn player(level: &RuntimeLevel) -> PlayerBody {
    PlayerBody::spawn(level).unwrap()
}

/// The momentum the player gets in one tic, `drop` above the floor.
fn pushed(level: &mut RuntimeLevel, drop: f64) -> [f64; 2] {
    let mut body = player(level);
    let room = level.sector_id(ROOM_A).unwrap();
    level.sector_mut(room).unwrap().floor_height -= drop;
    step(level, Some(&mut body));
    momentum(&body)
}

fn step(level: &mut RuntimeLevel, player: Option<&mut PlayerBody>) {
    Pushers::new(level).step(level, player, SimulationRate::DEFAULT);
}

fn momentum(player: &PlayerBody) -> [f64; 2] {
    let momentum = player.momentum();
    [momentum.x, momentum.y]
}

fn actor_momentum(level: &RuntimeLevel, id: ActorId) -> [f64; 2] {
    let [x, y, _] = level.actor(id).unwrap().momentum;
    [x, y]
}

fn assert_near(found: [f64; 2], expected: [f64; 2]) {
    for (found, expected) in found.into_iter().zip(expected) {
        assert!((found - expected).abs() < 1e-9, "{found} not {expected}");
    }
}

/// Numbers worked out by hand from `T_Pusher`.
#[test]
fn wind_pushes_in_the_air_and_half_as_hard_on_the_floor() {
    let mut level = level(WIND, CompatLevel::Boom);
    assert_near(pushed(&mut level, 8.), PUSH);
    assert_near(pushed(&mut level, 0.), PUSH.map(|axis| axis / 2.));
}

#[test]
fn a_current_pushes_on_the_floor_alone() {
    let mut level = level(CURRENT, CompatLevel::Boom);
    assert_near(pushed(&mut level, 0.), PUSH);
    assert_near(pushed(&mut level, 8.), [0.; 2]);
}

/// The momentum the player gets in one tic, on a floor `depth` under water.
fn pushed_in_water(special: i32, depth: f64) -> [f64; 2] {
    let lines = [
        (p(-320., 0.), p(-256., 128.), Some(ROOM_A), None, 0),
        (p(-320., 0.), p(-256., 0.), Some(ROOM_B), None, 0),
    ];
    let mut level = corridor(128., START, &lines);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    for (line, special) in [(LINE, special), (LINE + 1, 242)] {
        level.set_test_line_special(line, special);
        level.set_test_line_tag(line, TAG);
    }
    level.set_test_sector_tag(ROOM_A, TAG);
    level.set_test_sector_light(ROOM_A, 255, PUSHER_BIT);
    level.set_test_start();
    let water = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(water).unwrap().floor_height = depth;
    let mut body = player(&level);
    step(&mut level, Some(&mut body));
    momentum(&body)
}

/// The eye is 41 units above the feet.
#[test]
fn deep_water_stops_wind_at_the_eye_and_lets_currents_work_at_any_height() {
    let half = PUSH.map(|axis| axis / 2.);
    assert_near(pushed_in_water(WIND, -1.), PUSH);
    assert_near(pushed_in_water(WIND, 0.), half);
    assert_near(pushed_in_water(WIND, 41.), half);
    assert_near(pushed_in_water(WIND, 42.), [0.; 2]);
    assert_near(pushed_in_water(CURRENT, -1.), [0.; 2]);
    assert_near(pushed_in_water(CURRENT, 0.), PUSH);
    assert_near(pushed_in_water(CURRENT, 42.), PUSH);
}

#[test]
fn a_tic_pushes_as_hard_at_every_rate() {
    for steps_per_tic in [1, 2, 4] {
        let hz = 35.0 * f64::from(steps_per_tic);
        let rate = SimulationRate::new(hz).unwrap();
        let mut level = level(CURRENT, CompatLevel::Boom);
        let mut body = player(&level);
        let pushers = Pushers::new(&level);
        for _ in 0..steps_per_tic {
            pushers.step(&mut level, Some(&mut body), rate);
        }
        assert_near(momentum(&body), PUSH);
    }
}

#[test]
fn a_pusher_needs_boom_rules_its_sector_type_and_a_body_there() {
    for special in [WIND, CURRENT, POINT] {
        let mut level = level(special, CompatLevel::Doom19);
        level.add_test_thing(SOURCE, 0.0, PUSH_POINT, ROOM_A);
        assert!(Pushers::new(&level).pushers.is_empty());
    }
    for special in [WIND, CURRENT] {
        let mut level = level(special, CompatLevel::Boom);
        level.set_test_sector_light(ROOM_A, 255, 0);
        assert_eq!(pushed(&mut level, 0.), [0.; 2], "no sector bit");

        level.set_test_sector_light(ROOM_A, 255, PUSHER_BIT);
        level.set_test_sector_light(ROOM_B, 255, PUSHER_BIT);
        level.set_test_sector_tag(ROOM_A, 0);
        level.set_test_sector_tag(ROOM_B, TAG);
        assert_eq!(pushed(&mut level, 0.), [0.; 2], "another room");
    }
}

#[test]
fn a_body_that_passes_walls_is_not_pushed() {
    for special in [WIND, CURRENT, POINT] {
        let mut level = level(special, CompatLevel::Boom);
        level.add_test_thing(SOURCE, 0.0, PUSH_POINT, ROOM_A);
        let mut body = player(&level);
        body.toggle_no_clipping();
        step(&mut level, Some(&mut body));
        assert_eq!(momentum(&body), [0.; 2], "{special}");
    }
}

#[test]
fn wind_and_currents_push_dolls_but_no_monsters() {
    for (special, share) in [(WIND, 0.5), (CURRENT, 1.)] {
        let mut level = level(special, CompatLevel::Boom);
        level.add_test_thing(p(-30., 0.), 0.0, PLAYER_ONE, ROOM_A);
        level.add_test_thing(START, 0.0, PLAYER_ONE, ROOM_A);
        level.set_test_start();
        level.start_test_doom_game(SkillLevel::Medium);
        let doll =
            level.actors().find(|actor| actor.is_voodoo_doll()).unwrap().id();
        let monster = level.add_test_monster(p(-90., 0.), ZOMBIEMAN);
        step(&mut level, None);
        assert_near(
            actor_momentum(&level, doll),
            PUSH.map(|axis| axis * share),
        );
        assert_eq!(actor_momentum(&level, monster), [0.; 2]);
    }
}

/// Numbers worked out by hand from MBF's `PIT_PushThing`: the line is 40
/// long and the body 40 away, so 40 * 128 / (40 * 40 + 1).
#[test]
fn a_point_pushes_away_or_pulls_near() {
    let speed = 5120. / 1601.;
    for (thing, expected) in [(PUSH_POINT, speed), (PULL_POINT, -speed)] {
        let mut level = point_level(thing);
        let monster = level.add_test_monster(START, ZOMBIEMAN);
        assert_near(pushed(&mut level, 0.), [expected, 0.]);
        assert_near(actor_momentum(&level, monster), [expected, 0.]);
    }
}

#[test]
fn a_point_reaches_twice_the_length_of_its_line() {
    let mut level = point_level(PUSH_POINT);
    let near = level.add_test_monster(p(-20.5, 0.), ZOMBIEMAN);
    let far = level.add_test_monster(p(-20., 0.), ZOMBIEMAN);
    step(&mut level, None);
    assert!(actor_momentum(&level, near)[0] > 0.);
    assert_eq!(actor_momentum(&level, far), [0.; 2]);
}

#[test]
fn a_body_on_the_point_itself_stays() {
    let mut level = point_level(PULL_POINT);
    let monster = level.add_test_monster(SOURCE, ZOMBIEMAN);
    step(&mut level, None);
    assert_eq!(actor_momentum(&level, monster), [0.; 2]);
}

#[test]
fn a_point_needs_a_thing_in_its_sector_at_this_skill() {
    let without = level(POINT, CompatLevel::Boom);
    assert!(Pushers::new(&without).pushers.is_empty());

    let mut elsewhere = level(POINT, CompatLevel::Boom);
    elsewhere.add_test_thing(p(80., 0.), 0.0, PUSH_POINT, ROOM_B);
    assert!(Pushers::new(&elsewhere).pushers.is_empty());

    // The test thing has no skill flag, so a game leaves it out.
    let mut filtered = point_level(PUSH_POINT);
    filtered.set_test_doom_format();
    assert!(Pushers::new(&filtered).pushers.is_empty());
}

#[test]
fn the_last_thing_in_the_sector_counts() {
    let mut level = point_level(PUSH_POINT);
    level.add_test_thing(SOURCE, 0.0, PULL_POINT, ROOM_A);
    assert!(pushed(&mut level, 0.)[0] < 0.);
}

#[test]
fn a_point_pushes_neither_the_dead_nor_the_hidden() {
    let mut level = point_level(PUSH_POINT);
    let corpse = level.add_test_monster(START, ZOMBIEMAN);
    level.damage_actor(corpse, 1000, None);
    let before = actor_momentum(&level, corpse);
    step(&mut level, None);
    assert_eq!(actor_momentum(&level, corpse), before);

    // A closed door hides room B, 130 units away, from a longer line.
    for (door, moves) in [(128., true), (0., false)] {
        let lines = [(p(-320., 0.), p(-220., 0.), Some(ROOM_A), None, 0)];
        let mut level = corridor(door, START, &lines);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            CompatLevel::Boom,
        ));
        level.set_test_line_special(LINE, POINT);
        level.set_test_line_tag(LINE, TAG);
        level.set_test_sector_tag(ROOM_A, TAG);
        level.set_test_sector_light(ROOM_A, 255, PUSHER_BIT);
        level.set_test_line_flags(0, TWO_SIDED);
        level.set_test_line_flags(1, TWO_SIDED);
        level.add_test_thing(SOURCE, 0.0, PUSH_POINT, ROOM_A);
        let monster = level.add_test_monster(p(60., 0.), ZOMBIEMAN);
        step(&mut level, None);
        assert_eq!(actor_momentum(&level, monster)[0] > 0., moves);
    }
}
