use std::collections::HashSet;

use super::*;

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
