use std::ops::ControlFlow;

use super::movement::{
    FRICTION, MAX_ELAPSED_SECONDS, STOP_SPEED, THRUST_PER_MOVE,
};
use super::position::{BLOCKING_LINE, CONTACT_TOLERANCE};
use super::substep::MAX_SUBSTEP_DISTANCE;
use super::*;
use crate::level::SkillLevel;
use crate::things::DoomPickupKind;
use crate::{BeholdPower, LineCrossing};
use redlink_definitions::actors::StateLabel;

type Line = (MapPoint, MapPoint, Option<usize>, Option<usize>, u32);
fn p(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}
fn level(lines: &[Line]) -> RuntimeLevel {
    RuntimeLevel::test_level(&[(0., 128.)], lines, p(0., 0.))
}
fn levels(sectors: &[(f64, f64)], lines: &[Line]) -> RuntimeLevel {
    RuntimeLevel::test_level(sectors, lines, p(0., 0.))
}
fn wall(x: f64) -> Line {
    (p(x, -100.), p(x, 100.), Some(0), None, 0)
}
#[test]
fn f64_large_coordinates_retain_collision_precision() {
    let map = RuntimeLevel::test_level(
        &[(0., 128.)],
        &[wall(1_000_000_001.)],
        p(1_000_000_000., 0.),
    );
    let check = check_position(&map, p(1_000_000_000., 0.)).unwrap();
    assert!(!check.fits());
    assert_eq!(check.blocking_line, Some(0));
}
#[test]
fn one_sided_and_blocking_retain_reason() {
    let a = check_position(&level(&[wall(20.)]), p(20., 0.)).unwrap();
    assert_eq!(a.blocking_reason, Some(PositionBlockReason::OneSided));
    let line = (p(20., -100.), p(20., 100.), Some(0), Some(0), BLOCKING_LINE);
    assert_eq!(
        check_position(&level(&[line]), p(20., 0.)).unwrap().blocking_reason,
        Some(PositionBlockReason::ExplicitlyBlocking)
    );
}
#[test]
fn spawn_rejects_insufficient_opening() {
    let line = (p(0., -100.), p(0., 100.), Some(0), Some(1), 0);
    assert_eq!(
        PlayerBody::spawn(&levels(&[(0., 128.), (0., 55.)], &[line])),
        Err(PlayerSpawnError::InsufficientClearance)
    );
}
#[test]
fn spawn_rejects_one_sided_and_explicitly_blocking_boundaries() {
    assert_eq!(
        PlayerBody::spawn(&level(&[(
            p(0., -100.),
            p(0., 100.),
            Some(0),
            None,
            0
        )])),
        Err(PlayerSpawnError::InsufficientClearance)
    );
    assert_eq!(
        PlayerBody::spawn(&level(&[(
            p(0., -100.),
            p(0., 100.),
            Some(0),
            Some(0),
            BLOCKING_LINE,
        )])),
        Err(PlayerSpawnError::InsufficientClearance)
    );
}
#[test]
fn raised_floor_24_with_ceiling_under_80_rejects() {
    let line = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
    let map = levels(&[(0., 128.), (24., 79.)], &[line]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.velocity = PlayerVector { x: 200., y: 0. };
    b.advance(&map, 0.1);
    assert!(b.position.x <= 4.01 && b.position.y == 0.);
}
#[test]
fn slide_uses_actual_blocking_line_among_nearby_lines() {
    let horizontal = (p(-100., 20.), p(100., 20.), Some(0), Some(0), 0);
    let vertical = wall(20.);
    let map = level(&[horizontal, vertical]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.velocity = PlayerVector { x: 100., y: 100. };
    b.advance(&map, 0.1);
    assert!(
        b.position.y > 0.,
        "must slide along the vertical line that blocked the desired move"
    );
}
#[test]
fn slide_uses_the_ceiling_constraint_when_floor_and_ceiling_differ() {
    let floor_constraint = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
    let ceiling_constraint = (p(-100., 20.), p(100., 20.), Some(0), Some(2), 0);
    let map = levels(
        &[(0., 128.), (24., 128.), (0., 79.)],
        &[floor_constraint, ceiling_constraint],
    );
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.velocity = PlayerVector { x: 100., y: 100. };
    body.advance(&map, 0.1);
    assert!(body.position.x > 0., "ceiling line tangent is horizontal");
    assert!(body.position.y <= 4.01);
}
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
    b.update(&map, PlayerCommand::default(), 0.01);
    assert!(b.velocity.length() > before * 0.9);
}
#[test]
fn active_commands_handle_ledge_departures_and_landings_across_partitions() {
    let portal = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
    let ledge_map = levels(&[(0., 128.), (-64., 128.)], &[portal]);
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    let ledge_run = |partitions: &[f64], repeats: usize| {
        let mut body = PlayerBody::spawn(&ledge_map).unwrap();
        body.feet_z = 64.0;
        for _ in 0..repeats {
            for &elapsed in partitions {
                body.update(&ledge_map, command, elapsed);
            }
        }
        body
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
        for _ in 0..repeats {
            for &elapsed in partitions {
                body.update(&landing_map, command, elapsed);
            }
        }
        body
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
#[test]
fn huge_speed_and_elapsed_cannot_cross_wall() {
    let map = level(&[wall(20.)]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.velocity = PlayerVector { x: 1e12, y: 0. };
    b.advance(&map, 1e12);
    assert!(b.position.x < 20.);
}

#[test]
fn solid_decorations_block_and_slide_while_nonblocking_things_do_not() {
    let mut map = level(&[]);
    map.add_test_thing(p(48.0, 0.0), 0.0, 2028, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.velocity = PlayerVector { x: 400.0, y: 0.0 };
    body.advance(&map, 0.1);
    assert!(body.position.x <= 16.0);

    let mut slide_map = level(&[]);
    slide_map.add_test_thing(p(48.0, 0.0), 0.0, 2028, 0);
    let mut sliding = PlayerBody::spawn(&slide_map).unwrap();
    sliding.position = p(0.0, -24.0);
    sliding.velocity = PlayerVector { x: 400.0, y: -200.0 };
    sliding.advance(&slide_map, 0.1);
    assert!(sliding.position.x > 16.0);
    assert!(sliding.position.y < -24.0);

    for type_id in [34, 2014, 3001] {
        let mut open_map = level(&[]);
        open_map.add_test_thing(p(48.0, 0.0), 0.0, type_id, 0);
        let mut passing = PlayerBody::spawn(&open_map).unwrap();
        passing.velocity = PlayerVector { x: 400.0, y: 0.0 };
        passing.advance(&open_map, 0.1);
        assert_eq!(passing.position.x, 40.0, "Thing type {type_id}");
    }
}

#[test]
fn solid_things_are_infinitely_tall_unless_the_flag_is_off() {
    let walk = |ceiling: f64, infinitely_tall: bool| {
        let mut map = levels(&[(0.0, ceiling)], &[]);
        map.set_infinitely_tall_things(infinitely_tall);
        map.add_test_thing(p(48.0, 0.0), 0.0, 73, 0);
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.velocity = PlayerVector { x: 400.0, y: 0.0 };
        body.advance(&map, 0.1);
        body.position.x
    };
    assert!(walk(128.0, false) <= 16.0);
    assert!(walk(256.0, true) <= 16.0);
    assert_eq!(walk(256.0, false), 40.0);
}

#[test]
fn a_monster_below_blocks_a_body_passing_over_it_by_default() {
    let pass_over = |infinitely_tall: bool| {
        let mut map = levels(&[(0.0, 256.0)], &[]);
        map.set_infinitely_tall_things(infinitely_tall);
        map.add_test_monster(p(48.0, 0.0), 3004);
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.feet_z = 100.0;
        body.grounded = false;
        body.velocity = PlayerVector { x: 400.0, y: 0.0 };
        body.advance(&map, 0.1);
        body.position.x
    };
    assert!(pass_over(true) <= 16.0);
    assert_eq!(pass_over(false), 40.0);
}

#[test]
fn baby_and_nightmare_double_ammo_pickups() {
    let mut baby = PlayerInventory::new();
    assert!(baby.apply_pickup(
        DoomPickupKind::BulletClip,
        SkillLevel::Baby,
        false
    ));
    assert_eq!(baby.ammo(AmmoType::Bullets), 70);

    let mut medium = PlayerInventory::new();
    assert!(medium.apply_pickup(
        DoomPickupKind::BulletClip,
        SkillLevel::Medium,
        false
    ));
    assert_eq!(medium.ammo(AmmoType::Bullets), 60);

    let mut nightmare = PlayerInventory::new();
    assert!(nightmare.apply_pickup(
        DoomPickupKind::BulletClip,
        SkillLevel::Nightmare,
        false
    ));
    assert_eq!(nightmare.ammo(AmmoType::Bullets), 70);
}

#[test]
fn player_contacts_are_separate_from_the_motion_only_update() {
    let mut map = level(&[]);
    let item = map.add_test_thing(p(8.0, 0.0), 0.0, 2048, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let inventory = body.inventory();

    body.update(&map, PlayerCommand::default(), 0.05);
    assert_eq!(body.inventory(), inventory);
    assert!(!map.thing_collected(item));

    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);
    crate::step_player(
        &mut map,
        &mut movers,
        &mut body,
        PlayerCommand::default(),
        false,
        0.0,
    );
    assert!(map.thing_collected(item));
}

#[test]
fn health_armor_and_ammo_pickups_update_inventory_and_collect_once() {
    let mut map = level(&[]);
    let stimpack = map.add_test_thing(p(8.0, 0.0), 0.0, 2011, 0);
    let blue_armor = map.add_test_thing(p(12.0, 0.0), 0.0, 2019, 0);
    let bullet_box = map.add_test_thing(p(16.0, 0.0), 0.0, 2048, 0);
    let unsupported_thing = map.add_test_thing(p(20.0, 0.0), 0.0, 3001, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 90;
    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );

    let inventory = body.inventory();
    assert_eq!(inventory.health(), 100);
    assert_eq!(inventory.armor(), 200);
    assert_eq!(inventory.armor_class(), 2);
    assert_eq!(inventory.ammo(AmmoType::Bullets), 100);
    assert!(map.thing_collected(stimpack));
    assert!(map.thing_collected(blue_armor));
    assert!(map.thing_collected(bullet_box));
    assert!(!map.thing_collected(unsupported_thing));
    assert_eq!(map.thing_pickup_revision(), 3);
    assert_eq!(body.bonus_count, 18, "each pickup adds to the gold flash");

    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );
    assert_eq!(body.inventory(), inventory);
    assert_eq!(map.thing_pickup_revision(), 3);
}

#[test]
fn powerup_pickups_set_doom_power_state_and_persistent_map_access() {
    let mut map = level(&[]);
    let invulnerability = map.add_test_thing(p(8.0, 0.0), 0.0, 2022, 0);
    let invisibility = map.add_test_thing(p(8.0, 0.0), 0.0, 2024, 0);
    let radiation_suit = map.add_test_thing(p(8.0, 0.0), 0.0, 2025, 0);
    let computer_map = map.add_test_thing(p(8.0, 0.0), 0.0, 2026, 0);
    let duplicate_map = map.add_test_thing(p(8.0, 0.0), 0.0, 2026, 0);
    let light_amplification = map.add_test_thing(p(8.0, 0.0), 0.0, 2045, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();

    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| ControlFlow::Continue(()),
    );

    let powers = body.inventory().powers();
    assert_eq!(powers.invulnerability_tics(), 30 * 35);
    assert_eq!(powers.invisibility_tics(), 60 * 35);
    assert_eq!(powers.radiation_suit_tics(), 60 * 35);
    assert_eq!(powers.light_amplification_tics(), 120 * 35);
    assert!(powers.computer_map());
    assert!(map.thing_collected(invulnerability));
    assert!(map.thing_collected(invisibility));
    assert!(map.thing_collected(radiation_suit));
    assert!(map.thing_collected(computer_map));
    assert!(!map.thing_collected(duplicate_map));
    assert!(map.thing_collected(light_amplification));
}

#[test]
fn berserk_heals_to_one_hundred_and_remains_active() {
    let mut map = level(&[]);
    let berserk = map.add_test_thing(p(8.0, 0.0), 0.0, 2023, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 30;

    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| ControlFlow::Continue(()),
    );

    assert_eq!(body.inventory().health(), 100);
    assert!(body.inventory().powers().berserk());
    assert!(map.thing_collected(berserk));
}

#[test]
fn timed_powerups_advance_on_classic_tics_and_expire() {
    let mut map = level(&[]);
    let invulnerability = map.add_test_thing(p(8.0, 0.0), 0.0, 2022, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| ControlFlow::Continue(()),
    );
    assert!(map.thing_collected(invulnerability));

    for _ in 0..120 {
        body.update(&map, PlayerCommand::default(), 0.25);
    }

    assert_eq!(body.inventory().powers().invulnerability_tics(), 0);
}

#[test]
fn mega_sphere_sets_health_and_blue_armor_values() {
    let mut map = level(&[]);
    let mega_sphere = map.add_test_thing(p(8.0, 0.0), 0.0, 83, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 25;

    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| ControlFlow::Continue(()),
    );

    assert_eq!(body.inventory().health(), 200);
    assert_eq!(body.inventory().armor(), 200);
    assert_eq!(body.inventory().armor_class(), 2);
    assert!(map.thing_collected(mega_sphere));
}

#[test]
fn pickups_use_dooms_vertical_reach_from_the_players_feet() {
    let mut map = level(&[]);
    let lower_edge = map.add_test_thing(p(8.0, 0.0), -8.0, 2007, 0);
    let too_low = map.add_test_thing(p(8.0, 0.0), -9.0, 2008, 0);
    let upper_edge = map.add_test_thing(p(8.0, 0.0), 56.0, 2048, 0);
    let too_high = map.add_test_thing(p(8.0, 0.0), 57.0, 2046, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();

    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );

    assert!(map.thing_collected(lower_edge));
    assert!(!map.thing_collected(too_low));
    assert!(map.thing_collected(upper_edge));
    assert!(!map.thing_collected(too_high));
}

#[test]
fn full_inventory_does_not_consume_a_pickup_without_an_effect() {
    let mut map = level(&[]);
    let stimpack = map.add_test_thing(p(8.0, 0.0), 0.0, 2011, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );
    assert!(!map.thing_collected(stimpack));
    assert_eq!(map.thing_pickup_revision(), 0);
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
    b.update(&map, full, 1.0 / 35.0);
    assert!((b.velocity.x - 50.0 / 32.0 * FRICTION * 35.0).abs() < 1e-9);
    for _ in 0..20 {
        b.update(&map, full, 0.25);
    }
    let settled = settled_momentum(50.0 / 32.0) * 35.0;
    assert!((b.velocity.x - settled).abs() < 0.01, "{}", b.velocity.x);
    let speed = b.velocity.length();
    b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    assert!((b.velocity.length() - speed * FRICTION).abs() < 1e-9);
}

#[test]
fn a_released_player_stops_once_momentum_falls_below_the_stop_speed() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.velocity = PlayerVector { x: 8.0 * 35.0, y: 0.0 };
    let mut tics = 0;
    while b.velocity.length() > 0.0 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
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
    b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    assert!((b.velocity.x - speed * FRICTION * 35.0).abs() < 1e-9);
    b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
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
    b.update(&map, turning, 1.0 / 35.0);
    let lunge = 100.0 * THRUST_PER_MOVE * FRICTION * 35.0;
    assert!((b.velocity.x - lunge).abs() < 1e-9, "{}", b.velocity.x);
    assert_eq!(b.yaw_radians, 0.0);
    b.update(&map, turning, 1.0 / 35.0);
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
    b.update(&map, held, 1.0 / 35.0);
    assert!((b.position.x - 54.0).abs() < 1e-9, "{}", b.position.x);
    assert_eq!(b.yaw_radians, 0.0);
}

#[test]
fn an_elapsed_time_is_clamped_and_split_into_whole_tics() {
    let map = level(&[]);
    let full = PlayerCommand { forward: 1., ..Default::default() };
    let mut long = PlayerBody::spawn(&map).unwrap();
    let mut clamped = long;
    long.update(&map, full, 10.);
    clamped.update(&map, full, MAX_ELAPSED_SECONDS);
    assert_eq!(long, clamped);
    let mut whole = PlayerBody::spawn(&map).unwrap();
    let mut parts = whole;
    whole.update(&map, full, 7.0 / 35.0);
    for _ in 0..7 {
        parts.update(&map, full, 1.0 / 35.0);
    }
    assert_eq!(whole, parts);
    let mut slow = PlayerBody::spawn(&map).unwrap();
    for _ in 0..20 {
        slow.update(&map, full, 0.01);
    }
    let mut tics = PlayerBody::spawn(&map).unwrap();
    tics.update(&map, full, 7.0 / 35.0);
    assert_eq!(slow.position, tics.position);
}

#[test]
fn advance_displacement_is_partition_consistent() {
    let map = level(&[]);
    let mut whole = PlayerBody::spawn(&map).unwrap();
    let mut parts = whole;
    whole.velocity = PlayerVector { x: 100., y: 0. };
    parts.velocity = whole.velocity;
    whole.advance(&map, 0.1);
    for _ in 0..10 {
        parts.advance(&map, 0.01);
    }
    assert!((whole.position.x - parts.position.x).abs() < 1e-9);
}

#[test]
fn strafing_thrusts_sideways_and_diagonals_combine_both_moves() {
    let map = level(&[]);
    let mut right = PlayerBody::spawn(&map).unwrap();
    right.update(
        &map,
        PlayerCommand { strafe: 1., ..Default::default() },
        1.0 / 35.0,
    );
    assert!((right.velocity.y + 40.0 / 32.0 * FRICTION * 35.0).abs() < 1e-9);
    assert_eq!(right.velocity.x, 0.0);
    let mut diagonal = PlayerBody::spawn(&map).unwrap();
    diagonal.update(
        &map,
        PlayerCommand { forward: 1., strafe: -1., ..Default::default() },
        1.0 / 35.0,
    );
    assert!(diagonal.velocity.x > 0.0 && diagonal.velocity.y > 0.0);
}

#[test]
fn held_keys_build_classic_tic_commands_for_movement_and_turning() {
    let map = level(&[]);
    let mut walking = PlayerBody::spawn(&map).unwrap();
    let keys = TicInput { forward: true, ..TicInput::default() };
    walking.update(
        &map,
        PlayerCommand { input: keys, ..Default::default() },
        1.0 / 35.0,
    );
    assert!((walking.velocity.x - 25.0 / 32.0 * FRICTION * 35.0).abs() < 1e-9);
    let mut turning = PlayerBody::spawn(&map).unwrap();
    let yaw = turning.yaw_radians;
    let left = TicInput { turn_left: true, ..TicInput::default() };
    turning.update(
        &map,
        PlayerCommand { input: left, ..Default::default() },
        1.0 / 35.0,
    );
    let slow_turn = 320.0 / 65536.0 * std::f64::consts::TAU;
    assert!((turning.yaw_radians - yaw - slow_turn).abs() < 1e-12);
}

#[test]
fn flush_contact_is_not_a_collision() {
    // A body resting exactly one radius from a wall fits, as in classic
    // Doom; anything measurably closer does not.
    assert!(check_position(&level(&[wall(16.)]), p(0., 0.)).unwrap().fits());
    assert!(!check_position(&level(&[wall(15.9)]), p(0., 0.)).unwrap().fits());
}
#[test]
fn nearest_blocking_line_is_reported_with_complete_bounds() {
    let far_wall = wall(12.);
    let near_wall = (p(-100., 4.), p(100., 4.), Some(0), None, 0);
    let portal = (p(-100., -8.), p(100., -8.), Some(0), Some(1), 0);
    let map = levels(&[(0., 128.), (16., 96.)], &[far_wall, near_wall, portal]);
    let check = check_position(&map, p(0., 0.)).unwrap();
    assert_eq!(check.blocking_line, Some(1));
    assert_eq!(check.blocking_reason, Some(PositionBlockReason::OneSided));
    // The portal is listed after both walls and still contributes.
    assert_eq!((check.floor_z, check.ceiling_z), (16., 96.));
    assert_eq!(check.floor_constraint_line, Some(2));
    assert_eq!(check.ceiling_constraint_line, Some(2));
}
#[test]
fn body_slides_around_a_wall_end_instead_of_along_the_wall() {
    // The wall ends at (20, 0). A body below and left of that corner,
    // moving up and right, must round the corner rather than stop.
    let map = level(&[(p(20., 0.), p(20., 1000.), Some(0), None, 0)]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.position = p(0., -20.);
    body.yaw_radians = 60.0_f64.to_radians();
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    for _ in 0..60 {
        body.update(&map, command, 1.0 / 60.0);
    }
    assert!(body.position.y > 40., "stopped at {:?}", body.position);
    assert!(check_position(&map, body.position).unwrap().fits());
    assert!(body.position.x < 20., "ended at {:?}", body.position);
}
#[test]
fn doorway_exactly_as_wide_as_the_body_admits_only_a_centred_box() {
    let left_jamb = (p(-100., 0.), p(-16., 0.), Some(0), None, 0);
    let right_jamb = (p(16., 0.), p(100., 0.), Some(0), None, 0);
    let map = level(&[left_jamb, right_jamb]);
    for (start_x, passes) in [(-9.0, false), (0.0, true), (3.0, false)] {
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.position = p(start_x, -40.);
        body.yaw_radians = std::f64::consts::FRAC_PI_2;
        let command = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..600 {
            body.update(&map, command, 1.0 / 60.0);
        }
        assert_eq!(
            body.position.y > 40.,
            passes,
            "start x {start_x} stopped at {:?}",
            body.position
        );
    }
}

#[test]
fn a_box_keeps_further_from_a_diagonal_wall_than_its_radius() {
    let wall = (p(-100., 200.), p(200., -100.), Some(0), None, 0);
    let map = level(&[wall]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.velocity = PlayerVector { x: 400.0, y: 400.0 };
    body.advance(&map, 0.1);
    let gap = (100.0 - body.position.x - body.position.y) / 2.0_f64.sqrt();
    let corner_reach = PLAYER_RADIUS * 2.0_f64.sqrt();
    assert!((gap - corner_reach).abs() < 1.0, "{gap}");
}
#[test]
fn unreachable_step_is_the_constraint_even_under_a_passable_low_ceiling() {
    // The body already touches a passable low-ceiling portal (north) and
    // then reaches a 160-unit step (east). It must slide north along
    // the step instead of treating the ceiling portal as the obstacle.
    let low_ceiling = (p(768., 480.), p(896., 480.), Some(0), Some(1), 0);
    let tall_step = (p(896., 480.), p(896., 448.), Some(0), Some(2), 0);
    let step_below = (p(896., 448.), p(896., 384.), Some(0), Some(2), 0);
    let map = RuntimeLevel::test_level(
        &[(-128., 128.), (-128., 0.), (32., 128.)],
        &[low_ceiling, tall_step, step_below],
        p(879.99, 464.0154),
    );
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.yaw_radians = 76.0_f64.to_radians();
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    for _ in 0..30 {
        body.update(&map, command, 1.0 / 60.0);
    }
    assert!(body.position.y > 480., "stopped at {:?}", body.position);
    assert_eq!(body.feet_z, -128.);
}
#[test]
fn concave_corner_stops_the_body_without_entering_either_wall() {
    let east = wall(20.);
    let north = (p(-100., 20.), p(100., 20.), Some(0), None, 0);
    let map = level(&[east, north]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.yaw_radians = std::f64::consts::FRAC_PI_4;
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    for _ in 0..600 {
        body.update(&map, command, 1.0 / 60.0);
        assert!(check_position(&map, body.position).unwrap().fits());
    }
    let reach = 20. - (PLAYER_RADIUS - CONTACT_TOLERANCE);
    assert!((body.position.x - reach).abs() < MAX_SUBSTEP_DISTANCE);
    assert!((body.position.y - reach).abs() < MAX_SUBSTEP_DISTANCE);
}
#[test]
fn sliding_while_unsupported_clears_grounded() {
    let map = level(&[wall(20.)]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.feet_z = 64.0;
    body.velocity = PlayerVector { x: 500., y: 100. };
    body.advance(&map, 0.01);
    assert!(body.position.y > 0., "the move must have slid");
    assert!(!body.grounded());
}
#[test]
fn strafe_moves_toward_the_body_right_hand_side() {
    let map = level(&[]);
    // Facing east, the right-hand side is south (negative Y).
    let mut east = PlayerBody::spawn(&map).unwrap();
    let right = PlayerCommand { strafe: 1.0, ..Default::default() };
    east.update(&map, right, 0.25);
    assert!(east.position.y < -1.0);
    assert!(east.position.x.abs() < 1e-9);
    // Facing north, the right-hand side is east (positive X).
    let mut north = PlayerBody::spawn(&map).unwrap();
    north.yaw_radians = std::f64::consts::FRAC_PI_2;
    north.update(&map, right, 0.25);
    assert!(north.position.x > 1.0);
    let left = PlayerCommand { strafe: -1.0, ..Default::default() };
    let mut west = PlayerBody::spawn(&map).unwrap();
    west.yaw_radians = std::f64::consts::FRAC_PI_2;
    west.update(&map, left, 0.25);
    assert!(west.position.x < -1.0);
}
#[test]
fn eye_stays_below_the_top_of_the_body() {
    let map = level(&[]);
    let body = PlayerBody::spawn(&map).unwrap();
    let (_, eye_z) = body.eye_position();
    assert_eq!(eye_z, body.feet_z() + 41.0);
    assert!(eye_z < body.feet_z() + PLAYER_HEIGHT);
}
#[test]
fn nonfinite_command_and_body_updates_are_unchanged() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let before = b;
    b.update(
        &map,
        PlayerCommand { forward: f64::NAN, ..Default::default() },
        0.1,
    );
    b.update(&map, PlayerCommand::default(), f64::INFINITY);
    assert_eq!(b, before);
}

#[test]
fn crossings_follow_accepted_movement_in_travel_order() {
    let portal = |x| (p(x, -100.), p(x, 100.), Some(0), Some(0), 0);
    let mut map = level(&[portal(5.), portal(3.), portal(3.)]);
    for line in 0..3 {
        map.set_test_line_special(line, 2);
    }
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut events = Vec::new();
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    body.update_with_crossings(&mut map, command, 0.1, |_, _, event| {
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
    let portal = (p(-100., 3.), p(100., 3.), Some(0), Some(0), 0);
    let behind_wall = (p(4., -100.), p(4., 100.), Some(0), Some(0), 0);
    let mut map = level(&[wall(17.), portal, behind_wall]);
    for line in 0..3 {
        map.set_test_line_special(line, 2);
    }
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut events = Vec::new();
    let command =
        PlayerCommand { forward: 1.0, strafe: -1.0, ..Default::default() };
    body.update_with_crossings(&mut map, command, 0.2, |_, _, event| {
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
    let portal = |x| (p(x, -100.), p(x, 100.), Some(0), Some(0), 0);
    let mut map = level(&[portal(1.), portal(2.)]);
    for line in 0..2 {
        map.set_test_line_special(line, 2);
    }
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut events = Vec::new();
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    body.update_with_crossings(&mut map, command, 0.1, |_, _, event| {
        events.push(event.line);
        ControlFlow::Break(())
    });
    assert_eq!(events, [0]);
}

#[test]
fn player_damage_applies_armor_invulnerability_and_death() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.armor = 10;
    body.inventory.armor_class = 1;

    assert_eq!(body.apply_damage(20), 14);
    assert_eq!((body.inventory.health(), body.inventory.armor()), (86, 4));

    body.inventory.powers.invulnerability_tics = 1;
    assert_eq!(body.apply_damage(50), 0);
    body.inventory.powers.invulnerability_tics = 0;
    assert_eq!(body.apply_damage(100), 86);
    assert!(!body.is_alive());
    assert_eq!(body.inventory().health(), 0);
    assert_eq!(body.apply_damage(10), 0);
}

#[test]
fn keys_stay_behind_when_the_player_leaves_a_level() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.give_all_weapons(true);
    let next =
        PlayerBody::spawn_with_inventory(&map, body.inventory_for_next_level())
            .unwrap();

    assert_eq!(body.keys, PlayerKeys::ALL);
    assert_eq!(next.keys, PlayerKeys::default());
    assert_eq!(next.inventory().armor(), body.inventory().armor());
}

#[test]
fn a_weapon_change_under_way_ends_with_the_level() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.select_weapon_slot(1);
    assert_eq!(body.inventory().pending_weapon(), Some(WeaponType::Fist));

    let next =
        PlayerBody::spawn_with_inventory(&map, body.inventory_for_next_level())
            .unwrap();
    assert_eq!(next.inventory().ready_weapon(), WeaponType::Pistol);
    assert_eq!(next.inventory().pending_weapon(), None);
}

#[test]
fn god_mode_restores_health_ignores_damage_and_lasts_to_the_next_level() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(30);

    assert!(body.toggle_god_mode());
    assert_eq!(body.inventory().health(), 100);
    assert_eq!(body.apply_damage(50), 0);
    assert_eq!(body.damage_count(), 30);
    assert!(body.inventory_for_next_level().god_mode());

    assert!(body.apply_damage(1000) > 0);
    assert!(!body.is_alive());

    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(body.toggle_god_mode());
    assert!(!body.toggle_god_mode());
    assert_eq!(body.apply_damage(50), 50);
}

/// Runs the sector special for world tics `from..to` of level time.
fn sector_tics(
    body: &mut PlayerBody,
    map: &mut RuntimeLevel,
    from: u32,
    to: u32,
) {
    for tic in from..to {
        map.set_level_tics(tic);
        body.sector_tic(map);
    }
}

#[test]
fn sector_hazards_damage_every_32_tics_of_level_time_and_respect_suits() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 5);
    let mut body = PlayerBody::spawn(&map).unwrap();
    sector_tics(&mut body, &mut map, 1, 32);
    assert_eq!(body.inventory().health(), 100);
    sector_tics(&mut body, &mut map, 32, 33);
    assert_eq!(body.inventory().health(), 90);
    sector_tics(&mut body, &mut map, 33, 64);
    assert_eq!(body.inventory().health(), 90);

    body.inventory.powers.radiation_suit_tics = 100;
    sector_tics(&mut body, &mut map, 64, 96);
    assert_eq!(body.inventory().health(), 90);
}

#[test]
fn partial_suit_protection_leaks_at_a_repeatable_one_in_fifty_one_rate() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 4);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.powers.radiation_suit_tics = 10_000;
    for hit in 0..50 {
        sector_tics(&mut body, &mut map, hit * 32, hit * 32 + 1);
        assert_eq!(body.inventory().health(), 100);
    }
    sector_tics(&mut body, &mut map, 50 * 32, 50 * 32 + 1);
    assert_eq!(body.inventory().health(), 80);
}

#[test]
fn exit_sector_requests_an_exit_when_health_reaches_ten() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 11);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(90);
    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);

    let outcome = crate::step_player(
        &mut map,
        &mut movers,
        &mut body,
        PlayerCommand::default(),
        false,
        1.0 / TIC_RATE,
    );

    assert_eq!(outcome.exit_request, Some(crate::ExitKind::Normal));
    assert_eq!(body.inventory().health(), 1);
    assert_eq!(body.apply_damage(50), 0);
    assert!(body.is_alive());
}

#[test]
fn the_exit_sector_turns_god_mode_off() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 11);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(body.toggle_god_mode());
    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);

    crate::step_player(
        &mut map,
        &mut movers,
        &mut body,
        PlayerCommand::default(),
        false,
        1.0 / TIC_RATE,
    );

    assert!(!body.inventory().god_mode());
}

#[test]
fn held_attack_fires_the_pistol_on_world_tics() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);
    let mut run_tics = |body: &mut PlayerBody, tics: u32| {
        for _ in 0..tics {
            movers.advance(&mut map, Some(body), 1.0 / 35.0);
        }
    };
    body.hold_attack(true);
    run_tics(&mut body, 21);
    assert_eq!(body.inventory().ammo(AmmoType::Bullets), 49);
    body.hold_attack(false);
    run_tics(&mut body, 35);
    assert_eq!(body.inventory().ammo(AmmoType::Bullets), 49);
    assert!(body.weapon().is_some_and(|weapon| weapon.flash().is_none()));
}

#[test]
fn pistol_bullets_fired_on_world_tics_damage_the_monster_ahead() {
    let mut map = level(&[]);
    let zombieman = map.add_test_monster(p(200., 0.), 3004);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);
    body.hold_attack(true);
    for _ in 0..21 {
        movers.advance(&mut map, Some(&mut body), 1.0 / 35.0);
    }
    let health = map.actor(zombieman).unwrap().health();
    assert!([5, 10, 15].contains(&(20 - health)), "{health}");
}

#[test]
fn firing_wakes_a_monster_that_faces_away_from_the_player() {
    let mut map = level(&[]);
    let zombieman = map.add_test_monster(p(200., 100.), 3004);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);
    let label = |map: &RuntimeLevel| {
        map.actor(zombieman).unwrap().state().unwrap().label()
    };
    for _ in 0..35 {
        movers.advance(&mut map, Some(&mut body), 1.0 / 35.0);
    }
    assert_eq!(label(&map), StateLabel::Spawn);
    body.hold_attack(true);
    for _ in 0..35 {
        movers.advance(&mut map, Some(&mut body), 1.0 / 35.0);
    }
    assert_ne!(label(&map), StateLabel::Spawn);
}

#[test]
fn monster_hits_on_world_tics_push_the_player_away() {
    let mut map = level(&[]);
    map.add_test_monster(p(60., 0.), 3001);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);
    for _ in 0..350 {
        movers.advance(&mut map, Some(&mut body), 1.0 / 35.0);
        if body.inventory().health() < 100 {
            break;
        }
    }
    let lost = 100 - body.inventory().health();
    assert!(lost > 0);
    // The imp's claw pushes `lost` times 12.5 over the player's mass of 100
    // map units per tic, 35 tics per second.
    let expected = -f64::from(lost) * 12.5 / 100. * 35.;
    assert!((body.velocity.x - expected).abs() < 1e-9, "{:?}", body.velocity);
    assert!(body.velocity.y.abs() < 1e-9);
}

#[test]
fn thrust_adds_classic_momentum_per_tic_to_the_velocity() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.thrust([1., -2.]);
    assert_eq!(body.velocity, PlayerVector { x: 35., y: -70. });
}

#[test]
fn a_dropped_clip_gives_half_the_ammo_and_disappears() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let zombieman = map.add_test_monster(p(30.0, 0.0), 3004);
    map.damage_actor(zombieman, 20, None);
    let revision = map.thing_pickup_revision();

    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        0.0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );

    assert_eq!(body.inventory().ammo(AmmoType::Bullets), 55);
    assert!(!map.actors().any(|actor| actor.is_dropped()));
    assert_eq!(map.thing_pickup_revision(), revision + 1);
}

#[test]
fn weapon_pickups_give_the_weapon_and_two_clips_or_one_when_dropped() {
    let shotgun = DoomPickupKind::Weapon(WeaponType::Shotgun);
    let mut inventory = PlayerInventory::new();
    assert!(inventory.owns_weapon(WeaponType::Fist));
    assert!(inventory.owns_weapon(WeaponType::Pistol));
    assert!(!inventory.owns_weapon(WeaponType::Shotgun));

    assert!(inventory.apply_pickup(shotgun, SkillLevel::Medium, false));
    assert!(inventory.owns_weapon(WeaponType::Shotgun));
    assert_eq!(inventory.ammo(AmmoType::Shells), 8);
    assert!(inventory.apply_pickup(shotgun, SkillLevel::Medium, true));
    assert_eq!(inventory.ammo(AmmoType::Shells), 12);
    assert!(inventory.apply_pickup(shotgun, SkillLevel::Baby, true));
    assert_eq!(inventory.ammo(AmmoType::Shells), 20);
}

#[test]
fn an_owned_weapon_without_ammo_stays_where_it_lies() {
    let chainsaw = DoomPickupKind::Weapon(WeaponType::Chainsaw);
    let mut inventory = PlayerInventory::new();
    assert!(inventory.apply_pickup(chainsaw, SkillLevel::Medium, false));
    assert!(inventory.owns_weapon(WeaponType::Chainsaw));
    assert!(!inventory.apply_pickup(chainsaw, SkillLevel::Medium, false));
}

#[test]
fn damage_adds_to_the_pain_flash_up_to_100_and_fades_once_a_tic() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 200;
    body.apply_damage(30);
    assert_eq!(body.damage_count(), 30);
    body.inventory.powers.invulnerability_tics = 1;
    body.apply_damage(30);
    assert_eq!(body.damage_count(), 30);
    body.inventory.powers.invulnerability_tics = 0;

    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);
    for _ in 0..10 {
        crate::step_player(
            &mut map,
            &mut movers,
            &mut body,
            PlayerCommand::default(),
            false,
            1.0 / TIC_RATE,
        );
    }
    assert_eq!(body.damage_count(), 20);
    body.apply_damage(150);
    assert_eq!(body.damage_count(), 100);
}

#[test]
fn the_player_remembers_where_the_monster_that_hurt_them_stood() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let zombieman = map.add_test_monster(p(-200.0, 0.0), 3004);
    let mut movers =
        crate::SectorMovers::new(&map, crate::SimulationRate::DEFAULT);
    for _ in 0..35 * 30 {
        crate::step_player(
            &mut map,
            &mut movers,
            &mut body,
            PlayerCommand::default(),
            false,
            1.0 / TIC_RATE,
        );
        if body.inventory().health() < 100 {
            break;
        }
    }
    assert!(body.inventory().health() < 100);
    let position = map.actor(zombieman).unwrap().position();
    assert_eq!(body.attacker(), Some(position));

    body.apply_damage(1);
    assert_eq!(body.attacker(), None);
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
fn the_damage_count_takes_the_full_damage_even_past_the_health_left() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 5;
    assert_eq!(body.apply_damage(30), 5);
    assert_eq!(body.damage_count(), 30);
}

#[test]
fn bodies_collide_as_squares_so_corners_touch_where_circles_would_not() {
    let mut map = level(&[]);
    map.add_test_thing(p(0.0, 0.0), 0.0, 2028, 0);
    let touching = |at: MapPoint| {
        super::overlapping_solid_thing(
            &map,
            at,
            0.0,
            PLAYER_RADIUS,
            56.0,
            false,
        )
        .is_some()
    };
    assert!(touching(p(30.0, 30.0)));
    assert!(!touching(p(33.0, 0.0)));
}

#[test]
fn a_hitscan_tests_the_whole_box_not_a_circle() {
    let center = p(0.0, 0.0);
    let through_corner = super::segment_box_fractions(
        p(-40.0, 14.0),
        p(40.0, 14.0),
        center,
        16.0,
    );
    assert!(through_corner.is_some());
    let past = super::segment_box_fractions(
        p(-40.0, 17.0),
        p(40.0, 17.0),
        center,
        16.0,
    );
    assert!(past.is_none());
}

#[test]
fn the_view_pose_lies_between_the_last_two_tics_and_leaves_the_mouse_alone() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let forward = PlayerCommand { forward: 1., ..Default::default() };
    b.update(&map, forward, 3.0 / 35.0);
    let end = b.position;
    b.tic_remainder = 0.0;
    assert_eq!(b.view_pose().0, b.tic_start_position);
    b.update(&map, forward, 0.5 / 35.0);
    let (half, _, _) = b.view_pose();
    let start = b.tic_start_position;
    assert!((half.x - (start.x + end.x) * 0.5).abs() < 1e-9);
    assert_eq!(b.position, end);
    let mouse = PlayerCommand { yaw_delta_radians: 0.25, ..Default::default() };
    let yaw = b.view_pose().2;
    b.update(&map, mouse, 0.0);
    assert!((b.view_pose().2 - yaw - 0.25).abs() < 1e-9);
}

#[test]
fn a_teleport_is_not_interpolated_and_a_keyboard_turn_is() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let forward = PlayerCommand { forward: 1., ..Default::default() };
    b.update(&map, forward, 5.0 / 35.0);
    assert!(b.teleport_to(&map, p(50., 0.), 90));
    b.tic_remainder = 0.5;
    assert_eq!(b.view_pose().0, p(50., 0.));
    for _ in 0..18 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    }
    let turning = PlayerCommand {
        input: TicInput { turn_left: true, ..TicInput::default() },
        ..Default::default()
    };
    b.update(&map, turning, 1.0 / 35.0);
    b.tic_remainder = 0.5;
    let (_, _, yaw) = b.view_pose();
    assert!((b.yaw_radians - yaw - b.tic_turn_radians * 0.5).abs() < 1e-9);
    assert!(b.tic_turn_radians > 0.0);
}

#[test]
fn a_fall_starts_at_two_units_and_gains_one_per_tic() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.feet_z = 60.0;
    b.grounded = false;
    let mut heights = Vec::new();
    for _ in 0..4 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
        heights.push(b.feet_z);
    }
    assert_eq!(heights, [60.0, 58.0, 55.0, 51.0]);
}

#[test]
fn a_hard_landing_squats_the_view_and_it_recovers_to_standing_height() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.feet_z = 100.0;
    b.grounded = false;
    let mut lowest = f64::MAX;
    for _ in 0..80 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
        lowest = lowest.min(b.view_height);
    }
    assert!(lowest < PLAYER_EYE_HEIGHT - 4.0, "{lowest}");
    assert!(lowest >= PLAYER_EYE_HEIGHT / 2.0);
    assert_eq!(b.view_height, PLAYER_EYE_HEIGHT);
    assert_eq!(b.feet_z, 0.0);

    let mut soft = PlayerBody::spawn(&map).unwrap();
    soft.feet_z = 10.0;
    soft.grounded = false;
    for _ in 0..10 {
        soft.update(&map, PlayerCommand::default(), 1.0 / 35.0);
        assert_eq!(soft.view_height, PLAYER_EYE_HEIGHT);
    }
}

#[test]
fn stepping_up_keeps_the_eye_steady_and_lets_it_rise_back() {
    let step = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
    let back_wall = (p(40., -100.), p(40., 100.), Some(1), None, 0);
    let map = levels(&[(0., 128.), (16., 128.)], &[step, back_wall]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let forward = PlayerCommand { forward: 1., ..Default::default() };
    let mut eye = b.eye_position().1;
    let mut stepped = false;
    for _ in 0..60 {
        b.update(&map, forward, 1.0 / 35.0);
        let next = b.eye_position().1;
        assert!((next - eye).abs() < 4.0, "eye jumped from {eye} to {next}");
        stepped |= b.view_height < PLAYER_EYE_HEIGHT;
        eye = next;
    }
    assert!(stepped);
    assert_eq!(b.feet_z, 16.0);
    assert_eq!(eye, 16.0 + PLAYER_EYE_HEIGHT);
}

#[test]
fn the_view_height_is_drawn_between_tics() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.feet_z = 100.0;
    b.grounded = false;
    for _ in 0..3 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    }
    b.tic_remainder = 0.5;
    let (_, z, _) = b.view_pose();
    let expected = (b.tic_start_view_z + b.feet_z + b.view_height) / 2.0;
    assert!((z - expected).abs() < 1e-9);
    assert!(b.tic_start_view_z > b.feet_z + b.view_height);
}

fn view_z_range(map: &mut RuntimeLevel, command: PlayerCommand) -> (f64, f64) {
    let mut b = PlayerBody::spawn(map).unwrap();
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for tic in 0..60 {
        map.set_level_tics(tic);
        b.update(map, command, 1.0 / 35.0);
        if tic >= 20 {
            low = low.min(b.view_z - b.feet_z);
            high = high.max(b.view_z - b.feet_z);
        }
    }
    (low, high)
}

#[test]
fn running_bobs_the_view_by_up_to_eight_units_each_way() {
    let mut map = level(&[]);
    let run = PlayerCommand { forward: 1., ..Default::default() };
    let (low, high) = view_z_range(&mut map, run);
    assert!((high - (PLAYER_EYE_HEIGHT + 8.0)).abs() < 0.05, "{high}");
    assert!((low - (PLAYER_EYE_HEIGHT - 8.0)).abs() < 0.05, "{low}");
    let (still_low, still_high) =
        view_z_range(&mut map, PlayerCommand::default());
    assert_eq!((still_low, still_high), (PLAYER_EYE_HEIGHT, PLAYER_EYE_HEIGHT));
}

#[test]
fn a_dead_player_sinks_and_turns_to_face_the_killer() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.yaw_radians = 0.0;
    b.apply_damage_from(200, Some(p(0., 100.)));
    assert!(!b.is_alive());
    let flash = b.damage_count();
    b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    assert_eq!(b.view_height, PLAYER_EYE_HEIGHT - 1.0);
    assert!((b.yaw_radians - 5f64.to_radians()).abs() < 1e-9);
    assert_eq!(b.damage_count(), flash);
    for _ in 0..17 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    }
    assert!((b.yaw_radians - 90f64.to_radians()).abs() < 1e-9);
    assert_eq!(b.damage_count(), flash);
    b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    assert_eq!(b.damage_count(), flash - 1);
    for _ in 0..40 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    }
    assert_eq!(b.view_height, 6.0);
    assert!((b.view_pose().1 - (b.feet_z + 6.0)).abs() < 1e-9);
}

#[test]
fn a_crushed_player_stays_on_the_floor_with_the_eye_above_it() {
    for dead in [false, true] {
        let mut map = level(&[]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        if dead {
            b.apply_damage(200);
        }
        let sector = map.sector_id(0).unwrap();
        for ceiling in (0..=128).rev() {
            let ceiling = f64::from(ceiling);
            map.sector_mut(sector).unwrap().ceiling_height = ceiling;
            b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
            assert_eq!(b.feet_z, 0.0, "ceiling {ceiling}");
            assert!(b.grounded);
            let limit = (ceiling - 4.0).max(1.0);
            assert!((1.0..=limit).contains(&b.view_z), "{}", b.view_z);
        }
        let standing = if dead { 6.0 } else { PLAYER_EYE_HEIGHT };
        assert_eq!(b.view_height, standing);
    }
}

#[test]
fn a_dead_body_slides_to_a_stop_with_its_momentum() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.apply_damage(200);
    b.thrust([10.0, 0.0]);
    b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    assert!((b.position.x - 10.0).abs() < 1e-9);
    for _ in 0..200 {
        b.update(&map, PlayerCommand::default(), 1.0 / 35.0);
    }
    assert_eq!(b.velocity, PlayerVector::ZERO);
    assert!(b.position.x > 50.0);
}

#[test]
fn classic_sliding_keeps_only_the_rest_of_the_move_along_a_wall() {
    let slide = |classic: bool| {
        let mut map = level(&[(p(20., 100.), p(20., -100.), Some(0), None, 0)]);
        map.set_classic_wall_sliding(classic);
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.velocity = PlayerVector { x: 10.0 * TIC_RATE, y: 10.0 * TIC_RATE };
        body.update(&map, PlayerCommand::default(), 1.0 / TIC_RATE);
        (body.position, body.velocity.scale(1.0 / (TIC_RATE * FRICTION)))
    };
    let (position, momentum) = slide(true);
    let stop = 0.4 - 1.0 / 32.0;
    assert!((position.x - 10.0 * stop).abs() < 1e-9, "{position:?}");
    assert!((position.y - (10.0 * stop + 6.0)).abs() < 1e-9, "{position:?}");
    assert!(momentum.x == 0.0 && (momentum.y - 6.0).abs() < 1e-9);
    let (position, momentum) = slide(false);
    assert!(
        position.x > 3.7 && (position.y - 10.0).abs() < 1e-9,
        "{position:?}"
    );
    assert!(momentum.x == 0.0 && (momentum.y - 10.0).abs() < 1e-9);
}

#[test]
fn classic_sliding_steps_along_one_axis_past_a_thing() {
    let mut map = level(&[]);
    map.add_test_thing(p(40.0, 0.0), 0.0, 2028, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.velocity = PlayerVector { x: 10.0 * TIC_RATE, y: 10.0 * TIC_RATE };
    body.update(&map, PlayerCommand::default(), 1.0 / TIC_RATE);
    assert_eq!(body.position, p(0.0, 10.0));
    let momentum = body.velocity.scale(1.0 / (TIC_RATE * FRICTION));
    assert!(
        (momentum.x - 10.0).abs() < 1e-9 && (momentum.y - 10.0).abs() < 1e-9
    );
}

#[test]
fn classic_sliding_turns_the_rest_along_a_diagonal_wall_by_cheap_length() {
    let wall = (p(-100., 200.), p(200., -100.), Some(0), None, 0);
    let map = level(&[wall]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.position = p(30.0, 30.0);
    body.velocity = PlayerVector { x: 3.0 * TIC_RATE, y: 9.0 * TIC_RATE };
    body.update(&map, PlayerCommand::default(), 1.0 / TIC_RATE);
    // A third of the move is left; the cheap length of (3, 9) is 10.5.
    let along = 10.5 / 90.0_f64.sqrt();
    let momentum = body.velocity.scale(1.0 / (TIC_RATE * FRICTION));
    assert!((momentum.x + along).abs() < 1e-9, "{momentum:?}");
    assert!((momentum.y - along).abs() < 1e-9, "{momentum:?}");
}

#[test]
fn the_view_palette_follows_damage_berserk_pickups_and_the_suit() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert_eq!(body.view_palette(), 0);
    body.bonus_count = 6;
    assert_eq!(body.view_palette(), 10);
    body.bonus_count = 30;
    assert_eq!(body.view_palette(), 12);
    body.damage_count = 1;
    assert_eq!(body.view_palette(), 2, "the first red palette is skipped");
    body.damage_count = 100;
    assert_eq!(body.view_palette(), 8);
    body.damage_count = 0;
    body.bonus_count = 0;
    assert!(body.inventory.apply_pickup(
        DoomPickupKind::Berserk,
        SkillLevel::default(),
        false
    ));
    assert_eq!(body.view_palette(), 3);
    body.inventory.powers.advance(700);
    assert_eq!(body.view_palette(), 2);
    body.inventory.powers.advance(68);
    assert_eq!(body.view_palette(), 0);
    for (suit_tics, palette) in [(200, 13), (100, 0), (104, 13)] {
        body.inventory.powers.radiation_suit_tics = suit_tics;
        assert_eq!(body.view_palette(), palette, "{suit_tics} suit tics");
    }
}

#[test]
fn invulnerability_and_light_amplification_fix_the_colormap_and_blink_out() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert_eq!(body.fixed_colormap(), None);
    assert!(body.inventory.apply_pickup(
        DoomPickupKind::LightAmplification,
        SkillLevel::default(),
        false
    ));
    assert_eq!(body.fixed_colormap(), Some(1));
    body.inventory.powers.invulnerability_tics = 200;
    assert_eq!(body.fixed_colormap(), Some(32));
    for (tics, colormap) in [(128, None), (120, Some(32)), (112, None)] {
        body.inventory.powers.invulnerability_tics = tics;
        assert_eq!(body.fixed_colormap(), colormap, "{tics} tics left");
    }
}

#[test]
fn an_invisible_player_draws_the_weapon_as_fuzz_until_it_blinks_out() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(!body.weapon_fuzz());
    assert!(body.inventory.apply_pickup(
        DoomPickupKind::Invisibility,
        SkillLevel::default(),
        false
    ));
    assert!(body.weapon_fuzz());
    body.inventory.powers.advance(60 * 35 - 120);
    assert!(body.weapon_fuzz(), "120 tics left blink on");
    body.inventory.powers.advance(8);
    assert!(!body.weapon_fuzz(), "112 tics left blink off");
}

#[test]
fn no_clipping_passes_walls_and_touches_nothing() {
    let mut map = level(&[wall(20.)]);
    let stimpack = map.add_test_thing(p(40.0, 0.0), 0.0, 2011, 0);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(body.toggle_no_clipping());
    body.inventory.health = 50;
    body.velocity = PlayerVector { x: 10.0 * TIC_RATE, y: 0.0 };
    body.update_with_crossings(
        &mut map,
        PlayerCommand::default(),
        4.0 / TIC_RATE,
        |_, _, _| ControlFlow::Continue(()),
    );
    assert!(body.position.x > 30.0, "{:?}", body.position);
    assert!(!map.thing_collected(stimpack));
    assert!(!body.toggle_no_clipping());
}

#[test]
fn choppers_give_the_chainsaw_and_a_single_tic_of_invulnerability() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.give_choppers();
    assert!(body.inventory().owns_weapon(WeaponType::Chainsaw));
    assert_eq!(body.inventory().powers().invulnerability_tics(), 1);
}

#[test]
fn idbehold_gives_a_power_then_leaves_it_a_tic() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.toggle_power(BeholdPower::LightAmplification);
    assert_eq!(body.inventory().powers().light_amplification_tics(), 120 * 35);
    body.toggle_power(BeholdPower::LightAmplification);
    assert_eq!(body.inventory().powers().light_amplification_tics(), 1);
    body.inventory.health = 40;
    body.toggle_power(BeholdPower::Strength);
    assert!(body.inventory().powers().berserk());
    assert_eq!(body.inventory().health(), 100);
    assert_eq!(body.inventory().ready_weapon(), WeaponType::Pistol);
    body.toggle_power(BeholdPower::Strength);
    assert!(!body.inventory().powers().berserk());
    body.toggle_power(BeholdPower::ComputerMap);
    body.toggle_power(BeholdPower::ComputerMap);
    assert!(body.inventory().powers().computer_map());
}

#[test]
fn a_secret_sector_counts_once_when_stood_in() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 9);
    let mut body = PlayerBody::spawn(&map).unwrap();
    sector_tics(&mut body, &mut map, 1, 40);
    assert_eq!(map.secret_totals().0, 1);
    assert_eq!(body.inventory().health(), 100);
}

#[test]
fn an_airborne_eye_stays_below_a_ceiling_that_squeezes_the_body() {
    let map = levels(&[(0.0, 128.0)], &[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    // The ceiling pushes the body down to fit, so the eye, at most 41 above
    // the feet, cannot reach 4 below it even where the original would not
    // clamp it.
    body.feet_z = 88.0;
    body.grounded = false;
    body.advance(&map, 1.0 / 35.0);
    assert_eq!(body.feet_z, 128.0 - 56.0);
    assert!(body.view_z <= 124.0 - 11.0, "{}", body.view_z);
}

#[test]
fn a_short_slide_trace_meets_a_wall_beyond_its_end_only_with_the_vanilla_flag()
{
    // The wall at x = 20 ends at y = 30, above the leading corners at
    // y = 16, but the same blockmap block holds both.
    let hit = |whole_lines: bool| {
        let mut map = RuntimeLevel::test_level(
            &[(0., 128.)],
            &[
                (p(-200., -200.), p(-200., 200.), Some(0), None, 0),
                (p(20., 60.), p(20., 30.), Some(0), None, 0),
            ],
            p(0., 0.),
        );
        let mut flags = map.profile().flags;
        flags.slide_traces_whole_lines = whole_lines;
        map.set_compatibility_flags(flags);
        let body = PlayerBody::spawn(&map).unwrap();
        body.nearest_slide_line(&map, PlayerVector { x: 10., y: 0. })
    };
    assert_eq!(hit(true), Some((0.4, 1)));
    assert_eq!(hit(false), None);
}

#[test]
fn a_wall_whose_line_runs_through_the_body_does_not_stop_a_short_slide() {
    // The wall's line, y = 8, passes between the body's centre and its
    // upper corners, which never cross it.
    let map = RuntimeLevel::test_level(
        &[(0., 128.)],
        &[
            (p(-200., -200.), p(-200., 200.), Some(0), None, 0),
            (p(40., 8.), p(100., 8.), Some(0), None, 0),
        ],
        p(0., 0.),
    );
    let body = PlayerBody::spawn(&map).unwrap();
    assert!(map.profile().flags.slide_traces_whole_lines);
    let hit = body.nearest_slide_line(&map, PlayerVector { x: 10., y: 0. });
    assert_eq!(hit, None);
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
        body.update(&map, PlayerCommand::default(), 1.0 / 35.0);
        body.velocity.x
    };
    assert_eq!(slide(true), -2. * TIC_RATE);
    assert!(slide(false) > -2. * TIC_RATE);
}
#[test]
fn hugging_a_wall_does_not_squeeze_the_body_into_a_passage_as_wide_as_it() {
    let one_sided = |from, to| (from, to, Some(0), None, 0);
    let lines = [
        one_sided(p(-16., -200.), p(-16., 200.)),
        one_sided(p(16., 200.), p(16., 0.)),
        one_sided(p(16., 0.), p(200., 0.)),
        one_sided(p(200., 0.), p(200., -200.)),
        one_sided(p(200., -200.), p(-16., -200.)),
        one_sided(p(-16., 200.), p(16., 200.)),
    ];
    let map = RuntimeLevel::test_level(&[(0., 128.)], &lines, p(60., -100.));
    for degrees in (91..=135).step_by(2) {
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.yaw_radians = f64::from(degrees).to_radians();
        let command = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..240 {
            body.update(&map, command, 1.0 / 35.0);
        }
        assert!(body.position.y < 0., "{degrees}: in to {:?}", body.position);
    }
}
