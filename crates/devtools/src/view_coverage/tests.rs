use std::collections::HashSet;

use redlink_definitions::{
    CompatLevel, GameDefinitions, MapLinedef, MapVertex,
};

use super::*;
use crate::tests::room;

#[test]
fn only_transparent_pixels_count_as_uncovered() {
    let screenshot = Screenshot {
        width: 3,
        height: 1,
        rgba: vec![0, 0, 0, 255, 6, 9, 14, 0, 6, 9, 14, 255],
    };
    assert_eq!(uncovered_pixels(&screenshot), 1);
}

#[test]
fn successive_views_face_every_way_and_look_up_and_down() {
    let first: Vec<_> = (0..8).map(facing).collect();
    let angles: HashSet<_> =
        first.iter().map(|(angle, _)| *angle as u32).collect();
    assert_eq!(angles.len(), 8);
    let level = first.iter().filter(|(_, pitch)| *pitch == 0.0).count();
    assert_eq!(level, 4);
    assert!(first.iter().any(|(_, pitch)| *pitch < 0.0));
    assert!(first.iter().any(|(_, pitch)| *pitch > 0.0));
}

#[test]
fn a_line_with_one_sector_on_both_sides_bounds_nothing() {
    let mut map = room::map();
    // One such line west of the room's center, one in the void to the east.
    for x in [-64.0, 256.0] {
        let start = map.vertices.len();
        map.vertices.extend([-64.0, 64.0].map(|y| MapVertex { x, y }));
        let side = map.linedefs[0].front;
        map.linedefs.push(MapLinedef {
            start,
            end: start + 1,
            front: side,
            back: side,
            flags: 4,
            special: 0,
            tag: 0,
        });
    }
    let profile = RuntimeLevel::start_profile(&map, CompatLevel::Doom19);
    let level = RuntimeLevel::start(
        &map,
        profile,
        GameDefinitions::builtin(),
        &|_| None,
        &[],
        LevelOptions::default(),
        None,
    )
    .unwrap();
    let toward =
        |x, direction| sector_toward(&level, MapPoint { x, y: 0.0 }, direction);

    assert!(toward(0.0, (-1.0, 0.0)));
    assert!(!toward(224.0, (1.0, 0.0)));
    // From beyond the line, the first other one is the back of a wall.
    assert!(!toward(300.0, (-1.0, 0.0)));
}
