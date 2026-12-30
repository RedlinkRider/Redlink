use serde_json::{Value, from_value, to_value};

use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::movers::tests::{ROOM_A, ROOM_B, corridor, p};
use crate::{PlayerBody, World};

/// The first line that [`rooms`] adds to the corridor.
const FIRST: usize = 10;
const TAG_A: i32 = 5;
const TAG_B: i32 = 6;

/// Two rooms with tags, and lines given by special and tag.
fn rooms(lines: &[(i32, i32)]) -> RuntimeLevel {
    let line = (p(0., 500.), p(0., 530.), Some(ROOM_A), None, 0);
    let mut level = corridor(128., p(-60., 0.), &vec![line; lines.len()]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Mbf21,
    ));
    for (index, &(special, tag)) in lines.iter().enumerate() {
        level.set_test_line_special(FIRST + index, special);
        level.set_test_line_tag(FIRST + index, tag);
    }
    level.set_test_sector_tag(ROOM_A, TAG_A);
    level.set_test_sector_tag(ROOM_B, TAG_B);
    level.set_test_start();
    level
}

fn colormaps(level: &RuntimeLevel) -> [Option<LineCrossing>; 2] {
    [ROOM_A, ROOM_B].map(|index| level.sectors().nth(index).unwrap().colormap)
}

#[test]
fn a_level_starts_with_the_colormap_of_the_last_line_of_each_tag() {
    let level =
        rooms(&[(2075, TAG_A), (2075, TAG_A), (2075, 0), (2077, TAG_B)]);
    let last = Some(LineCrossing::at_front(FIRST + 1));
    assert_eq!(colormaps(&level), [last, None]);
}

#[test]
fn a_line_that_is_set_off_colors_its_sectors_until_the_level_starts_again() {
    // By walking over it, once and again and again.
    for (special, once) in [(2076, true), (2077, false)] {
        let level = rooms(&[(2075, TAG_A), (special, TAG_A)]);
        let body = PlayerBody::spawn(&level).unwrap();
        let mut world = World::new(level, body);
        let start = colormaps(world.level());
        let from_back = LineCrossing { line: FIRST + 1, from_front: false };
        world.cross_line(from_back);
        assert_eq!(colormaps(world.level()), [Some(from_back), None]);
        let line = world.level().line(FIRST + 1).unwrap();
        assert_eq!(line.special.is_special(), !once, "{special}");

        let saved: Value = to_value(world.save()).unwrap();
        let level = rooms(&[(2075, TAG_A), (special, TAG_A)]);
        let body = PlayerBody::spawn(&level).unwrap();
        let mut restored = World::new(level, body);
        restored.restore(from_value(saved).unwrap()).unwrap();
        assert_eq!(colormaps(restored.level()), [Some(from_back), None]);

        let skill = world.level().skill();
        world.level_mut().start_new_game(skill);
        assert_eq!(colormaps(world.level()), start);
    }
}
