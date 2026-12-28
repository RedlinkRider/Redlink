//! Positions that block the body, and moving in collision substeps.

use super::super::substep::MAX_SUBSTEP_DISTANCE;
use super::*;
use crate::level::{
    BLOCKING_LINE, CONTACT_TOLERANCE, PLAYER_RADIUS, PositionBlockReason,
    PositionQueryInput, check_position, overlapping_solid_thing,
    query_position, segment_box_fractions,
};

#[test]
fn player_query_borrows_the_blocking_line_indices() {
    let level = level(&[wall(10.)]);
    let input = PositionQueryInput::player(p(0., 0.), 0.);
    let result = query_position(&level, input).unwrap();
    assert!(!result.fits());
    assert_eq!(result.contacted_lines(), &[0]);
    assert_eq!(result.geometry.blocking_line, Some(0));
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
fn lines_can_block_players_alone() {
    let line = (p(20., -100.), p(20., 100.), Some(0), Some(0), 0x2000);
    let map = level(&[line]);
    let spot = p(20., 0.);
    assert!(!check_position(&map, spot).unwrap().fits());
    let anyone = PositionQueryInput::player(spot, 0.);
    assert!(query_position(&map, anyone).unwrap().fits());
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
    let two_sided = (p(-100., -8.), p(100., -8.), Some(0), Some(1), 0);
    let map =
        levels(&[(0., 128.), (16., 96.)], &[far_wall, near_wall, two_sided]);
    let check = check_position(&map, p(0., 0.)).unwrap();
    assert_eq!(check.blocking_line, Some(1));
    assert_eq!(check.blocking_reason, Some(PositionBlockReason::OneSided));
    // The two-sided line is listed after both walls and still contributes.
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
    for _ in 0..35 {
        body.run_tics(&map, command, 1);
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
        for _ in 0..350 {
            body.run_tics(&map, command, 1);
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
    // The body already touches a passable two-sided line under a low ceiling
    // (north) and then reaches a 160-unit step (east). It must slide north
    // along the step instead of treating the low ceiling as the obstacle.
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
    for _ in 0..17 {
        body.run_tics(&map, command, 1);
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
    for _ in 0..350 {
        body.run_tics(&map, command, 1);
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
fn bodies_collide_as_squares_so_corners_touch_where_circles_would_not() {
    let mut map = level(&[]);
    map.add_test_thing(p(0.0, 0.0), 0.0, 2028, 0);
    let touching = |at: MapPoint| {
        overlapping_solid_thing(&map, at, 0.0, PLAYER_RADIUS, 56.0, false)
            .is_some()
    };
    assert!(touching(p(30.0, 30.0)));
    assert!(!touching(p(33.0, 0.0)));
}

#[test]
fn a_hitscan_tests_the_whole_box_not_a_circle() {
    let center = p(0.0, 0.0);
    let through_corner =
        segment_box_fractions(p(-40.0, 14.0), p(40.0, 14.0), center, 16.0);
    assert!(through_corner.is_some());
    let past =
        segment_box_fractions(p(-40.0, 17.0), p(40.0, 17.0), center, 16.0);
    assert!(past.is_none());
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
            body.run_tics(&map, command, 1);
        }
        assert!(body.position.y < 0., "{degrees}: in to {:?}", body.position);
    }
}

#[test]
fn running_into_a_wall_end_still_allows_turning_away() {
    let map = level(&[(p(20., 0.), p(20., 1000.), Some(0), None, 0)]);
    let command = PlayerCommand {
        input: crate::TicInput {
            forward: true,
            run: true,
            ..Default::default()
        },
        ..Default::default()
    };
    for degrees in [45_f64, 60., 75.] {
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.position = p(0., -20.);
        body.yaw_radians = degrees.to_radians();
        for _ in 0..12 {
            body.run_tics(&map, command, 1);
        }
        let turn = body.position;
        assert!(
            turn.y > 0.
                && !check_position(&map, p(turn.x + 4., turn.y))
                    .unwrap()
                    .fits(),
            "{degrees}: {turn:?}"
        );
        body.yaw_radians = std::f64::consts::PI;
        for _ in 0..35 {
            body.run_tics(&map, command, 1);
        }
        assert!(
            body.position.x < turn.x - 20.,
            "{degrees}: {:?}",
            body.position
        );
        assert!(check_position(&map, body.position).unwrap().fits());
    }
}
