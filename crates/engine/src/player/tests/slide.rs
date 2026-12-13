//! The classic wall sliding.

use super::super::movement::FRICTION;
use super::*;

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
