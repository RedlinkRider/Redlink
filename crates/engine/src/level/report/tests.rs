use super::{RuntimeLevel, WithoutEffect};
use crate::{CompatLevel, CompatibilityProfile, GameFamily, MapPoint};

/// A line special no rules define.
const UNDEFINED: i32 = 1000;
/// A generalized door, which the engine runs under Boom rules.
const BOOM_DOOR: i32 = 0x3c00;
/// Generalized stairs, which the engine does not build yet.
const BOOM_STAIRS: i32 = 0x3000;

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
    level.set_test_line_special(1, BOOM_STAIRS);
    let doom = level.without_effect();
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    let boom = level.without_effect();

    assert_eq!(doom.lines, [(BOOM_STAIRS, 1), (BOOM_DOOR, 1)].into());
    assert!(doom.unfinished_lines.is_empty());
    assert_eq!(boom.unfinished_lines, [(BOOM_STAIRS, 1)].into());
    assert!(boom.lines.is_empty());
}
