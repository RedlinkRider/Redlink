use super::*;

#[test]
fn screen_music_uses_classic_title_and_intermission_tracks() {
    assert_eq!(
        screen_track(GameScreen::Title, MapNamingScheme::Episodes, false),
        Some("D_INTRO"),
    );
    assert_eq!(
        screen_track(GameScreen::Title, MapNamingScheme::Numbered, false),
        Some("D_DM2TTL"),
    );
    assert_eq!(
        screen_track(
            GameScreen::Intermission,
            MapNamingScheme::Episodes,
            false
        ),
        Some("D_INTER"),
    );
    assert_eq!(
        screen_track(
            GameScreen::Intermission,
            MapNamingScheme::Numbered,
            false
        ),
        Some("D_DM2INT"),
    );
}

#[test]
fn finale_music_selects_bunny_and_cast_tracks() {
    assert_eq!(
        screen_track(GameScreen::FinaleArt, MapNamingScheme::Episodes, true),
        Some("D_BUNNY"),
    );
    assert_eq!(
        screen_track(GameScreen::Finale, MapNamingScheme::Episodes, false),
        Some("D_VICTOR"),
    );
    assert_eq!(
        screen_track(GameScreen::Finale, MapNamingScheme::Numbered, false),
        Some("D_READ_M"),
    );
    assert_eq!(
        screen_track(GameScreen::Cast, MapNamingScheme::Numbered, false),
        Some("D_EVIL"),
    );
}

#[test]
fn idmus_names_follow_the_classic_episode_and_numbered_slots() {
    let resources = ResourceStore::new();
    assert_eq!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Numbered,
            0,
            1,
        ),
        Some("D_RUNNIN"),
    );
    assert_eq!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Numbered,
            3,
            5,
        ),
        Some("D_DM2INT"),
    );
    assert_eq!(cheat_track(&resources, MapNamingScheme::Numbered, 3, 6), None,);
    assert_eq!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Episodes,
            1,
            1,
        ),
        Some("D_E1M1"),
    );
    assert_eq!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Episodes,
            4,
            5,
        ),
        Some("D_INTROA"),
    );
    assert_eq!(cheat_track(&resources, MapNamingScheme::Episodes, 0, 1), None,);
}

#[test]
fn selection_returns_none_when_the_selected_lump_is_not_mounted() {
    let resources = ResourceStore::new();
    assert_eq!(find_named_track(&resources, "D_INTRO", true), None);
    assert_eq!(find_named_track(&resources, "D_DM2TTL", false), None);
    assert_eq!(cheat_track(&resources, MapNamingScheme::Numbered, 0, 1), None,);
}

#[test]
fn a_music_line_plays_the_song_of_the_side_it_was_set_off_from() {
    let name = |name| LumpName::parse(name).unwrap();
    let mut wad = b"PWAD".to_vec();
    wad.extend(2_u32.to_le_bytes());
    wad.extend(12_u32.to_le_bytes());
    for song in [b"D_UPPER\0", b"D_LOWER\0"] {
        wad.extend([0; 8]);
        wad.extend(song);
    }
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("songs.wad", wad).unwrap();
    let songs = LineSongs(BTreeMap::from([
        (1, [Some(name("D_UPPER")), Some(name("D_LOWER"))]),
        (2, [None, Some(name("D_NOSONG"))]),
    ]));
    let after = |line, from_front, looping, resets, current| {
        let change = redlink_engine::SongChange { looping, resets };
        let change = MusicChange { line, from_front, change };
        songs.after(change, current, &resources)
    };
    let song = |lump, looping| Some(LevelSong { lump: name(lump), looping });
    let before = song("D_BEFORE", true);

    assert_eq!(after(1, true, true, false, before), song("D_UPPER", true));
    assert_eq!(after(1, false, false, true, None), song("D_LOWER", false));
    // No name: only a line that resets brings back the level's own song.
    assert_eq!(after(2, true, true, false, before), before);
    assert_eq!(after(2, true, false, true, before), None);
    // A song that no WAD has changes nothing.
    assert_eq!(after(2, false, true, true, before), before);
}
