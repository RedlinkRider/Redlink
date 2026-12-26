use super::{PULL_POINT, PUSH_POINT, RuntimeLevel, WithoutEffect};
use crate::{CompatLevel, CompatibilityProfile, GameFamily, MapPoint};

/// A line special no rules define.
const UNDEFINED: i32 = 1000;
/// A generalized door, which the engine runs under Boom rules.
const BOOM_DOOR: i32 = 0x3c00;
/// Deep water, which the engine does not make yet.
const DEEP_WATER: i32 = 242;

fn level() -> RuntimeLevel {
    let point = |x: f64| MapPoint { x, y: 0. };
    let line = |x| (point(x), point(x + 8.), Some(0), None, 0);
    let lines = [line(0.), line(8.), line(16.)];
    RuntimeLevel::test_level(&[(0., 128.)], &lines, point(0.))
}

#[test]
fn the_report_counts_each_number_without_an_effect_once() {
    let mut level = level();
    level.set_test_line_special(0, UNDEFINED);
    level.set_test_line_special(1, UNDEFINED);
    level.set_test_line_special(2, 1);
    let place = MapPoint { x: 0., y: 16. };
    for editor_number in [14, 2014, 3004, 5555, 5555] {
        level.add_test_thing(place, 0., editor_number, 0);
    }

    assert_eq!(
        level.without_effect(),
        WithoutEffect {
            lines: [(UNDEFINED, 2)].into(),
            things: [(5555, 2)].into(),
            ..WithoutEffect::default()
        }
    );
}

#[test]
fn the_rules_decide_which_line_specials_are_reported() {
    let mut level = level();
    level.set_test_line_special(0, BOOM_DOOR);
    level.set_test_line_special(1, DEEP_WATER);
    let doom = level.without_effect();
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    let boom = level.without_effect();

    assert_eq!(doom.lines, [(DEEP_WATER, 1), (BOOM_DOOR, 1)].into());
    assert!(doom.unfinished_lines.is_empty());
    assert_eq!(boom.unfinished_lines, [(DEEP_WATER, 1)].into());
    assert!(boom.lines.is_empty());
}

#[test]
fn the_points_that_push_and_pull_mark_places_under_boom_rules() {
    let mut level = level();
    for point in [PUSH_POINT, PULL_POINT] {
        level.add_test_thing(MapPoint { x: 0., y: 16. }, 0., point, 0);
    }
    assert_eq!(level.without_effect().things.len(), 2);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    assert!(level.without_effect().things.is_empty());
}
