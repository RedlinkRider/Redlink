//! The movement tic.

use std::ops::ControlFlow;

use super::super::movement::{STOP_SPEED, THRUST_PER_MOVE};
use super::*;
use crate::{LineCrossing, TicInput, World};

#[test]
fn ledge_clears_grounded_and_friction_on_release_is_airborne() {
    let line = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
    let map = levels(&[(0., 128.), (-64., 128.)], &[line]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.feet_z = 64.0;
    b.velocity = PlayerVector { x: 200., y: 0. };
    b.advance(&map, 0.01);
    assert!(!b.grounded());
    let before = b.velocity.length();
    b.run_tics(&map, PlayerCommand::default(), 1);
    assert!(b.velocity.length() > before * 0.9);
}

#[test]
fn active_commands_handle_ledge_departures_and_landings_across_partitions() {
    let two_sided = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
    let ledge_map = levels(&[(0., 128.), (-64., 128.)], &[two_sided]);
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    let ledge_run = |partitions: &[f64], repeats: usize| {
        let mut body = PlayerBody::spawn(&ledge_map).unwrap();
        body.feet_z = 64.0;
        let mut world = World::new(ledge_map.clone(), body);
        for _ in 0..repeats {
            for &elapsed in partitions {
                world.advance(command, false, elapsed);
            }
        }
        *world.body()
    };
    let mut at_144_partitions = [1.0 / 144.0; 15];
    at_144_partitions[14] = 1.0 / 360.0;
    let at_30 = ledge_run(&[1.0 / 30.0; 3], 1);
    let at_60 = ledge_run(&[1.0 / 60.0; 6], 1);
    let at_144 = ledge_run(&at_144_partitions, 1);
    let irregular = ledge_run(&[0.04, 0.01, 0.03, 0.02], 1);
    assert!(!at_30.grounded());
    for other in [at_60, at_144, irregular] {
        assert!((at_30.position.x - other.position.x).abs() < 1e-8);
        assert!((at_30.velocity.x - other.velocity.x).abs() < 1e-8);
        assert_eq!(at_30.grounded(), other.grounded());
    }

    let landing_map = level(&[]);
    let landing_run = |partitions: &[f64], repeats: usize| {
        let mut body = PlayerBody::spawn(&landing_map).unwrap();
        body.feet_z = 1.0;
        body.grounded = false;
        let mut world = World::new(landing_map.clone(), body);
        for _ in 0..repeats {
            for &elapsed in partitions {
                world.advance(command, false, elapsed);
            }
        }
        *world.body()
    };
    let landed_30 = landing_run(&[1.0 / 30.0; 30], 1);
    let landed_60 = landing_run(&[1.0 / 60.0; 60], 1);
    let landed_144 = landing_run(&[1.0 / 144.0; 144], 1);
    let landed_irregular = landing_run(&[0.071, 0.019, 0.043, 0.067], 5);
    assert!(landed_30.grounded());
    // Event response is bounded to one 1 ms command segment.
    for other in [landed_60, landed_144, landed_irregular] {
        assert!((landed_30.position.x - other.position.x).abs() < 0.5);
        assert!((landed_30.velocity.x - other.velocity.x).abs() < 1.0);
        assert_eq!(landed_30.grounded(), other.grounded());
    }
}

/// Momentum per tic the player settles at while pushing with `thrust` per
/// tic, after friction: the fixed point of `v = FRICTION * (v + thrust)`.
fn settled_momentum(thrust: f64) -> f64 {
    FRICTION * thrust / (1.0 - FRICTION)
}

#[test]
fn update_thrusts_once_per_tic_and_settles_at_the_classic_top_speed() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let full = PlayerCommand { forward: 1., ..Default::default() };
    b.run_tics(&map, full, 1);
    assert!((b.velocity.x - 50.0 / 32.0 * FRICTION * 35.0).abs() < 1e-9);
    b.run_tics(&map, full, 175);
    let settled = settled_momentum(50.0 / 32.0) * 35.0;
    assert!((b.velocity.x - settled).abs() < 0.01, "{}", b.velocity.x);
    let speed = b.velocity.length();
    b.run_tics(&map, PlayerCommand::default(), 1);
    assert!((b.velocity.length() - speed * FRICTION).abs() < 1e-9);
}

/// Distance per second at the settled speed, for the original's walking and
/// running moves of 25 and 50: each tic moves by the momentum before friction,
/// the fixed point of `v = FRICTION * v + thrust`.
#[test]
fn walking_and_running_settle_at_the_classic_distance_per_second() {
    let map = level(&[]);
    for (run, forward_move) in [(false, 25.0), (true, 50.0)] {
        let mut b = PlayerBody::spawn(&map).unwrap();
        let input = TicInput { forward: true, run, ..Default::default() };
        let command = PlayerCommand { input, ..Default::default() };
        b.run_tics(&map, command, 175);
        let start = b.position();
        b.run_tics(&map, command, 35);
        let thrust = forward_move * 2048.0 / 65536.0;
        let expected = 35.0 * thrust / (1.0 - 0xE800 as f64 / 65536.0);
        let moved = b.position().x - start.x;
        assert!((moved - expected).abs() < 0.01, "{moved} {expected}");
    }
}

#[test]
fn a_released_player_stops_once_momentum_falls_below_the_stop_speed() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.velocity = PlayerVector { x: 8.0 * 35.0, y: 0.0 };
    let mut tics = 0;
    while b.velocity.length() > 0.0 {
        b.run_tics(&map, PlayerCommand::default(), 1);
        tics += 1;
        assert!(tics < 200);
    }
    assert!((40..=60).contains(&tics), "{tics}");
}

#[test]
fn the_stop_test_sees_the_momentum_before_friction() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let speed = STOP_SPEED * 1.05;
    b.velocity = PlayerVector { x: speed * 35.0, y: 0.0 };
    b.run_tics(&map, PlayerCommand::default(), 1);
    assert!((b.velocity.x - speed * FRICTION * 35.0).abs() < 1e-9);
    b.run_tics(&map, PlayerCommand::default(), 1);
    assert_eq!(b.velocity, PlayerVector::ZERO);
}

#[test]
fn a_chainsaw_hit_lunges_straight_forward_on_the_next_tic() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let turning = PlayerCommand {
        input: TicInput { turn_left: true, ..TicInput::default() },
        ..Default::default()
    };
    b.lunge();
    b.run_tics(&map, turning, 1);
    let lunge = 100.0 * THRUST_PER_MOVE * FRICTION * 35.0;
    assert!((b.velocity.x - lunge).abs() < 1e-9, "{}", b.velocity.x);
    assert_eq!(b.yaw_radians, 0.0);
    b.run_tics(&map, turning, 1);
    assert!(b.yaw_radians > 0.0);
}

#[test]
fn the_teleport_pause_holds_the_command_but_not_a_push() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    assert!(b.teleport_to(&map, p(50., 0.), 0));
    let held = PlayerCommand {
        input: TicInput {
            forward: true,
            turn_left: true,
            ..TicInput::default()
        },
        ..Default::default()
    };
    b.thrust([4.0, 0.0]);
    b.run_tics(&map, held, 1);
    assert!((b.position.x - 54.0).abs() < 1e-9, "{}", b.position.x);
    assert_eq!(b.yaw_radians, 0.0);
}

#[test]
fn an_elapsed_time_is_clamped_and_split_into_whole_tics() {
    let map = level(&[]);
    let full = PlayerCommand { forward: 1., ..Default::default() };
    let world = World::new(map.clone(), PlayerBody::spawn(&map).unwrap());
    let run = |frames: &[f64]| {
        let mut world = world.clone();
        for &elapsed in frames {
            world.advance(full, false, elapsed);
        }
        *world.body()
    };
    assert_eq!(run(&[10.]), run(&[0.25]));
    assert_eq!(run(&[7.0 / 35.0]), run(&[1.0 / 35.0; 7]));
    assert_eq!(run(&[0.01; 20]).position, run(&[7.0 / 35.0]).position);
}

#[test]
fn strafing_thrusts_sideways_and_diagonals_combine_both_moves() {
    let map = level(&[]);
    let mut right = PlayerBody::spawn(&map).unwrap();
    right.run_tics(&map, PlayerCommand { strafe: 1., ..Default::default() }, 1);
    assert!((right.velocity.y + 40.0 / 32.0 * FRICTION * 35.0).abs() < 1e-9);
    assert_eq!(right.velocity.x, 0.0);
    let mut diagonal = PlayerBody::spawn(&map).unwrap();
    diagonal.run_tics(
        &map,
        PlayerCommand { forward: 1., strafe: -1., ..Default::default() },
        1,
    );
    assert!(diagonal.velocity.x > 0.0 && diagonal.velocity.y > 0.0);
}

#[test]
fn held_keys_build_classic_tic_commands_for_movement_and_turning() {
    let map = level(&[]);
    let mut walking = PlayerBody::spawn(&map).unwrap();
    let keys = TicInput { forward: true, ..TicInput::default() };
    walking.run_tics(
        &map,
        PlayerCommand { input: keys, ..Default::default() },
        1,
    );
    assert!((walking.velocity.x - 25.0 / 32.0 * FRICTION * 35.0).abs() < 1e-9);
    let mut turning = PlayerBody::spawn(&map).unwrap();
    let yaw = turning.yaw_radians;
    let left = TicInput { turn_left: true, ..TicInput::default() };
    turning.run_tics(
        &map,
        PlayerCommand { input: left, ..Default::default() },
        1,
    );
    let slow_turn = 320.0 / 65536.0 * std::f64::consts::TAU;
    assert!((turning.yaw_radians - yaw - slow_turn).abs() < 1e-12);
}

#[test]
fn strafe_moves_toward_the_body_right_hand_side() {
    let map = level(&[]);
    // Facing east, the right-hand side is south (negative Y).
    let mut east = PlayerBody::spawn(&map).unwrap();
    let right = PlayerCommand { strafe: 1.0, ..Default::default() };
    east.run_tics(&map, right, 8);
    assert!(east.position.y < -1.0);
    assert!(east.position.x.abs() < 1e-9);
    // Facing north, the right-hand side is east (positive X).
    let mut north = PlayerBody::spawn(&map).unwrap();
    north.yaw_radians = std::f64::consts::FRAC_PI_2;
    north.run_tics(&map, right, 8);
    assert!(north.position.x > 1.0);
    let left = PlayerCommand { strafe: -1.0, ..Default::default() };
    let mut west = PlayerBody::spawn(&map).unwrap();
    west.yaw_radians = std::f64::consts::FRAC_PI_2;
    west.run_tics(&map, left, 8);
    assert!(west.position.x < -1.0);
}

#[test]
fn pending_mouse_strafe_survives_zero_tics_and_is_consumed_once() {
    let map = level(&[]);
    let mut actual = PlayerBody::spawn(&map).unwrap();
    actual.run_tics(
        &map,
        PlayerCommand { mouse_strafe: 10.0, ..Default::default() },
        0,
    );
    actual.run_tics(&map, PlayerCommand::default(), 2);

    let mut expected = PlayerBody::spawn(&map).unwrap();
    expected.run_tics(
        &map,
        PlayerCommand { mouse_strafe: 10.0, ..Default::default() },
        1,
    );
    expected.run_tics(&map, PlayerCommand::default(), 1);
    assert_eq!(actual.position, expected.position);
    assert!(actual.position.y < 0.0);
}

#[test]
fn mouse_strafe_deltas_accumulate_before_a_tic() {
    let map = level(&[]);
    let mut actual = PlayerBody::spawn(&map).unwrap();
    actual.run_tics(
        &map,
        PlayerCommand { mouse_strafe: 4.0, ..Default::default() },
        0,
    );
    actual.run_tics(
        &map,
        PlayerCommand { mouse_strafe: 6.0, ..Default::default() },
        0,
    );
    actual.run_tics(&map, PlayerCommand::default(), 1);

    let mut expected = PlayerBody::spawn(&map).unwrap();
    expected.run_tics(
        &map,
        PlayerCommand { mouse_strafe: 10.0, ..Default::default() },
        1,
    );
    assert_eq!(actual.position, expected.position);
}

#[test]
fn huge_mouse_strafe_is_clamped_without_overflow() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.run_tics(
        &map,
        PlayerCommand { mouse_strafe: f64::MAX, ..Default::default() },
        1,
    );
    assert!(body.position.y < 0.0);
    assert!(body.position.y.is_finite());
}

#[test]
fn nonfinite_command_and_body_updates_are_unchanged() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let before = b;
    b.run_tics(
        &map,
        PlayerCommand { forward: f64::NAN, ..Default::default() },
        3,
    );
    assert_eq!(b, before);
    let mut world = World::new(map, b);
    world.advance(PlayerCommand::default(), false, f64::INFINITY);
    assert_eq!(*world.body(), before);
}

#[test]
fn crossings_follow_accepted_movement_in_travel_order() {
    let two_sided = |x| (p(x, -100.), p(x, 100.), Some(0), Some(0), 0);
    let mut map = level(&[two_sided(5.), two_sided(3.), two_sided(3.)]);
    for line in 0..3 {
        map.set_test_line_special(line, 2);
    }
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut events = Vec::new();
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    body.run_tics_with_crossings(&mut map, command, 3, |_, _, event| {
        events.push(event);
        ControlFlow::Continue(())
    });
    assert_eq!(
        events,
        [1, 2, 0].map(|line| LineCrossing { line, from_front: false })
    );
}

#[test]
fn crossings_follow_a_slide_instead_of_the_rejected_move() {
    let two_sided = (p(-100., 3.), p(100., 3.), Some(0), Some(0), 0);
    let behind_wall = (p(4., -100.), p(4., 100.), Some(0), Some(0), 0);
    let mut map = level(&[wall(17.), two_sided, behind_wall]);
    for line in 0..3 {
        map.set_test_line_special(line, 2);
    }
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut events = Vec::new();
    let command =
        PlayerCommand { forward: 1.0, strafe: -1.0, ..Default::default() };
    body.run_tics_with_crossings(&mut map, command, 7, |_, _, event| {
        events.push(event);
        ControlFlow::Continue(())
    });
    assert!(
        body.position().x < 2. && body.position().y > 3.,
        "{:?}",
        body.position()
    );
    assert_eq!(events, [LineCrossing { line: 1, from_front: true }]);
}

#[test]
fn crossing_callback_can_abort_the_remaining_motion() {
    let two_sided = |x| (p(x, -100.), p(x, 100.), Some(0), Some(0), 0);
    let mut map = level(&[two_sided(0.5), two_sided(1.)]);
    for line in 0..2 {
        map.set_test_line_special(line, 2);
    }
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut events = Vec::new();
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    body.run_tics_with_crossings(&mut map, command, 1, |_, _, event| {
        events.push(event.line);
        ControlFlow::Break(())
    });
    assert_eq!(events, [0]);
}

#[test]
fn thrust_adds_classic_momentum_per_tic_to_the_velocity() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.thrust([1., -2.]);
    assert_eq!(body.velocity, PlayerVector { x: 35., y: -70. });
}

#[test]
fn a_launch_throws_the_player_up_until_gravity_brings_them_down() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let floor = body.feet_z();
    body.launch(10.0);
    body.advance(&map, 0.1);
    assert!(body.feet_z() > floor);
    for _ in 0..40 {
        body.advance(&map, 0.1);
    }
    assert_eq!(body.feet_z(), floor);
}

#[test]
fn a_fall_starts_at_two_units_and_gains_one_per_tic() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.feet_z = 60.0;
    b.grounded = false;
    let mut heights = Vec::new();
    for _ in 0..4 {
        b.run_tics(&map, PlayerCommand::default(), 1);
        heights.push(b.feet_z);
    }
    assert_eq!(heights, [60.0, 58.0, 55.0, 51.0]);
}

#[test]
fn a_dead_body_slides_to_a_stop_with_its_momentum() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.apply_damage(200);
    b.thrust([10.0, 0.0]);
    b.run_tics(&map, PlayerCommand::default(), 1);
    assert!((b.position.x - 10.0).abs() < 1e-9);
    for _ in 0..200 {
        b.run_tics(&map, PlayerCommand::default(), 1);
    }
    assert_eq!(b.velocity, PlayerVector::ZERO);
    assert!(b.position.x > 50.0);
}

#[test]
fn no_clipping_passes_walls_and_touches_nothing() {
    let mut map = level(&[wall(20.)]);
    let stimpack = map.add_test_thing(p(40.0, 0.0), 0.0, 2011, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(body.toggle_no_clipping());
    body.inventory.health = 50;
    body.velocity = PlayerVector { x: 10.0 * TIC_RATE, y: 0.0 };
    body.run_tics_with_crossings(
        &mut map,
        PlayerCommand::default(),
        4,
        |_, _, _| ControlFlow::Continue(()),
    );
    assert!(body.position.x > 30.0, "{:?}", body.position);
    assert!(!map.thing_collected(stimpack));
    assert!(!body.toggle_no_clipping());
}

#[test]
fn a_dead_player_half_off_a_step_slides_on_only_with_the_vanilla_flag() {
    let slide = |vanilla: bool| {
        let line = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
        let mut map = levels(&[(0., 128.), (24., 128.)], &[line]);
        let mut flags = map.profile().flags;
        flags.corpses_slide_off_steps = vanilla;
        map.set_compatibility_flags(flags);
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.apply_damage(1000);
        // The box still overlaps the step while the centre is off it.
        body.position = p(10., 0.);
        body.feet_z = 24.;
        body.velocity = PlayerVector { x: -2. * TIC_RATE, y: 0. };
        body.run_tics(&map, PlayerCommand::default(), 1);
        body.velocity.x
    };
    assert_eq!(slide(true), -2. * TIC_RATE);
    assert!(slide(false) > -2. * TIC_RATE);
}

/// Momentum per tic east, and the part the view bobs by, after `tics` tics of
/// running on the floor a line of `length` makes.
fn run_on(length: f64, tics: u32) -> [f64; 2] {
    let mut map = level(&[wall(20_000.)]);
    map.set_test_friction(length);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let full = PlayerCommand { forward: 1., ..Default::default() };
    body.run_tics(&map, full, tics);
    [body.velocity.x, body.own_velocity.x].map(|speed| speed / TIC_RATE)
}

#[test]
fn ice_starts_slowly_keeps_sliding_and_bobs_as_elsewhere() {
    let (kept, thrust) = (62463. / 65536., 1048. / 2048.);
    let [speed, own] = run_on(150., 1);
    assert!((speed - 50. / 32. * thrust * kept).abs() < 1e-9);
    assert!((own - 50. / 32. * FRICTION).abs() < 1e-9);

    let mut map = level(&[wall(20_000.)]);
    map.set_test_friction(150.);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.velocity.x = 10. * TIC_RATE;
    body.run_tics(&map, PlayerCommand::default(), 1);
    assert!((body.momentum().x - 10. * kept).abs() < 1e-9);
}

#[test]
fn mud_slows_the_run_and_the_bob_with_it() {
    let (kept, thrust) = (59146. / 65536., 236. / 2048.);
    let [speed, own] = run_on(96., 1);
    assert!((speed - 50. / 32. * thrust * kept).abs() < 1e-9);
    assert!((own - 50. / 32. * thrust * FRICTION).abs() < 1e-9);
    let [normal, _] = run_on(100.5, 100);
    let [settled, _] = run_on(60., 100);
    assert!(settled < normal / 4., "{settled} of {normal}");
}

#[test]
fn a_body_that_passes_walls_ignores_friction() {
    let mut map = level(&[wall(20_000.)]);
    map.set_test_friction(150.);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.no_clipping = true;
    body.velocity.x = 10. * TIC_RATE;
    body.run_tics(&map, PlayerCommand::default(), 1);
    assert!((body.momentum().x - 10. * FRICTION).abs() < 1e-9);
}
