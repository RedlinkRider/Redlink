use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::movers::tests::{ROOM_A, corridor, p};

/// The translucent ones among lines given by special and tag, from 0.
fn translucent(compat: CompatLevel, lines: &[(i32, i32)]) -> Vec<usize> {
    let line = (p(0., 500.), p(8., 500.), Some(ROOM_A), None, 0);
    let mut level = corridor(128., p(-60., 0.), &vec![line; lines.len()]);
    level.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, compat));
    for (index, &(special, tag)) in lines.iter().enumerate() {
        level.set_test_line_special(10 + index, special);
        level.set_test_line_tag(10 + index, tag);
    }
    let lines = translucent_lines(&level);
    // Each names the sidedef of the line that makes it so.
    let front = |index| level.lines().nth(index).unwrap().front_sidedef;
    assert!(lines.iter().all(|(&line, &side)| {
        level.lines().enumerate().any(|(index, control)| {
            let own = index == line
                || control.tag == level.lines().nth(line).unwrap().tag;
            own && front(index) == side
        })
    }));
    lines.into_keys().map(|line| line - 10).collect()
}

#[test]
fn line_260_makes_the_lines_with_its_tag_translucent_or_itself() {
    let lines = [(260, 0), (0, 0), (260, 5), (0, 5), (1, 5), (0, 6)];
    assert_eq!(translucent(CompatLevel::Boom, &lines), [0, 2, 3, 4]);
    assert!(translucent(CompatLevel::Doom19, &lines).is_empty());
}
