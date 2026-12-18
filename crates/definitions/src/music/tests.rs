use super::*;

#[test]
fn episode_four_reuses_classic_songs_and_rejects_invalid_maps() {
    let expected = [
        "D_E3M4", "D_E3M2", "D_E3M3", "D_E1M5", "D_E2M7", "D_E2M4", "D_E2M6",
        "D_E2M5", "D_E1M9",
    ];
    for (index, track) in expected.into_iter().enumerate() {
        let map = LumpName::parse(&format!("E4M{}", index + 1)).unwrap();
        assert_eq!(classic_level_music(map), Some(track));
    }
    for map in ["MAP00", "MAP33", "E0M1", "E1M0", "NOTAMAP"] {
        assert_eq!(classic_level_music(LumpName::parse(map).unwrap()), None);
    }
}

#[test]
fn episodic_cheat_special_tracks_and_invalid_digits() {
    for (index, track) in
        ["D_INTER", "D_INTRO", "D_BUNNY", "D_VICTOR", "D_INTROA"]
            .into_iter()
            .enumerate()
    {
        assert_eq!(
            classic_cheat_music(MapNamingScheme::Episodes, 4, index as u8 + 1),
            Some(track)
        );
    }
    for (first, second) in [(0, 0), (1, 0), (2, 0), (3, 0), (4, 6), (1, 10)] {
        assert_eq!(
            classic_cheat_music(MapNamingScheme::Episodes, first, second),
            None
        );
    }
}

#[test]
fn numbered_cheat_digits_select_classic_tracks_and_reject_invalid_values() {
    assert_eq!(
        classic_cheat_music(MapNamingScheme::Numbered, 0, 1),
        Some("D_RUNNIN")
    );
    assert_eq!(
        classic_cheat_music(MapNamingScheme::Numbered, 1, 0),
        Some("D_DEAD")
    );
    assert_eq!(
        classic_cheat_music(MapNamingScheme::Numbered, 3, 2),
        Some("D_ULTIMA")
    );
    assert_eq!(
        classic_cheat_music(MapNamingScheme::Numbered, 3, 5),
        Some("D_DM2INT")
    );
    assert_eq!(classic_cheat_music(MapNamingScheme::Numbered, 3, 6), None);
    assert_eq!(classic_cheat_music(MapNamingScheme::Numbered, 1, 10), None);
}
