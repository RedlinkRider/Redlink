use super::IntermissionMap;

const TIC: f32 = 1.0 / 35.0 + 1e-6;

#[test]
fn only_doom_episodes_one_to_three_have_maps() {
    assert!(IntermissionMap::new("E1M1", Some("E1M2"), false, 0).is_some());
    assert!(IntermissionMap::new("E3M9", Some("E3M7"), false, 0).is_some());
    assert!(IntermissionMap::new("E4M1", Some("E4M2"), false, 0).is_none());
    assert!(IntermissionMap::new("MAP01", Some("MAP02"), false, 0).is_none());
}

#[test]
fn level_animations_show_only_for_the_level_entered() {
    let mut map = IntermissionMap::new("E2M2", Some("E2M3"), false, 0).unwrap();
    map.advance(TIC);
    let shown: Vec<_> =
        map.frames.iter().map(|(frame, _)| frame.is_some()).collect();
    assert_eq!(
        shown,
        [false, true, false, false, false, false, false, false, false]
    );
}

#[test]
fn the_secret_tower_waits_until_the_stats_are_counted() {
    let mut map = IntermissionMap::new("E2M5", Some("E2M9"), true, 0).unwrap();
    map.advance(TIC);
    assert_eq!((map.frames[7].0, map.frames[8].0), (None, Some(0)));
    map.restart(false);
    for _ in 0..23 {
        map.advance(TIC);
    }
    assert_eq!((map.frames[7].0, map.frames[8].0), (Some(2), Some(0)));
}

#[test]
fn always_animations_cycle_their_frames() {
    let mut map = IntermissionMap::new("E1M1", Some("E1M2"), false, 0).unwrap();
    for _ in 0..11 {
        map.advance(TIC);
    }
    assert!(map.frames.iter().all(|(frame, _)| frame.is_some()));
    for _ in 0..33 {
        map.advance(TIC);
    }
    assert!(
        map.frames
            .iter()
            .all(|(frame, _)| frame.is_some_and(|frame| frame < 3))
    );
}

#[test]
fn finished_levels_and_the_secret_level_are_marked() {
    let spots = |finished, entering, did_secret| {
        IntermissionMap::new(finished, Some(entering), did_secret, 0)
            .unwrap()
            .finished_spots()
            .collect::<Vec<_>>()
    };
    let levels = redlink_definitions::episode_map(1).unwrap().level_spots;
    assert_eq!(spots("E1M2", "E1M3", false), levels[..2]);
    assert_eq!(
        spots("E1M4", "E1M5", true),
        [&levels[..4], &levels[8..]].concat()
    );
    // Leaving the secret level for the fourth, the first three are marked.
    assert_eq!(
        spots("E1M9", "E1M4", true),
        [&levels[..3], &levels[8..]].concat()
    );
}
