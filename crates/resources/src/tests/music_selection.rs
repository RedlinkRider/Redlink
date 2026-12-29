use super::*;
use redlink_definitions::MapNamingScheme;

fn name(value: &str) -> LumpName {
    LumpName::parse(value).unwrap()
}

fn store_with(lumps: &[(&str, &[u8])]) -> ResourceStore {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("music.wad", wad(lumps)).unwrap();
    store
}

#[test]
fn level_music_uses_numbered_map_names_and_e4_fallbacks() {
    let store = store_with(&[
        ("D_RUNNIN", b"map one"),
        ("D_ULTIMA", b"map thirty two"),
        ("D_E3M2", b"episode fallback"),
        ("D_E4M1", b"authored episode four"),
    ]);
    let map01 = store.find_level_music(name("MAP01")).unwrap();
    let map32 = store.find_level_music(name("MAP32")).unwrap();
    let e4_fallback = store.find_level_music(name("E4M2")).unwrap();
    let e4_direct = store.find_level_music(name("E4M1")).unwrap();
    assert_eq!(store.original_name(map01), Some("D_RUNNIN"));
    assert_eq!(store.original_name(map32), Some("D_ULTIMA"));
    assert_eq!(store.original_name(e4_fallback), Some("D_E3M2"));
    assert_eq!(store.original_name(e4_direct), Some("D_E4M1"));
}

#[test]
fn a_song_a_patch_renames_is_found_by_its_new_name() {
    let store = store_with(&[
        ("D_E1M1", b"old"),
        ("D_NEW", b"new"),
        ("DEHACKED", b"Text 4 3\ne1m1new\n"),
    ]);
    let song = store.find_level_music(name("E1M1")).unwrap();
    assert_eq!(store.original_name(song), Some("D_NEW"));
}

#[test]
fn direct_music_lumps_work_for_custom_map_markers() {
    let store = store_with(&[("D_CUSTOM", b"custom map tune")]);
    let selected = store.find_level_music(name("CUSTOM")).unwrap();
    assert_eq!(store.original_name(selected), Some("D_CUSTOM"));
}

#[test]
fn cheat_music_special_slots_and_invalid_lower_digits_resolve_consistently() {
    let store = store_with(&[
        ("D_RUNNIN", b"slot 01"),
        ("D_DEAD", b"slot 10"),
        ("D_ULTIMA", b"slot 32"),
        ("D_DM2INT", b"numbered special slot"),
        ("D_INTROA", b"episodic special slot"),
    ]);
    let numbered = redlink_definitions::classic_cheat_music(
        MapNamingScheme::Numbered,
        3,
        5,
    )
    .unwrap();
    let episodic = redlink_definitions::classic_cheat_music(
        MapNamingScheme::Episodes,
        4,
        5,
    )
    .unwrap();
    assert_eq!(numbered, "D_DM2INT");
    assert_eq!(episodic, "D_INTROA");
    let slot35 = store.find_music(name(numbered), false).unwrap();
    let slot45 = store.find_music(name(episodic), false).unwrap();
    assert_eq!(store.original_name(slot35), Some("D_DM2INT"));
    assert_eq!(store.original_name(slot45), Some("D_INTROA"));
    for (digits, expected) in [
        ((0, 1), "D_RUNNIN"),
        ((1, 0), "D_DEAD"),
        ((3, 2), "D_ULTIMA"),
        ((3, 5), "D_DM2INT"),
    ] {
        let track = redlink_definitions::classic_cheat_music(
            MapNamingScheme::Numbered,
            digits.0,
            digits.1,
        )
        .unwrap();
        assert_eq!(track, expected);
    }
    assert!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Numbered,
            3,
            6
        )
        .is_none()
    );
    assert!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Numbered,
            1,
            10
        )
        .is_none()
    );
    assert!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Numbered,
            0,
            0
        )
        .is_none()
    );
    assert!(
        redlink_definitions::classic_cheat_music(
            MapNamingScheme::Episodes,
            1,
            0
        )
        .is_none()
    );
}

#[test]
fn opl_intro_prefers_intro_a_and_falls_back_to_intro_when_absent() {
    let store = store_with(&[("D_INTRO", b"fallback"), ("D_INTROA", b"OPL")]);
    let preferred = store.find_music(name("D_INTRO"), true).unwrap();
    let standard = store.find_music(name("D_INTRO"), false).unwrap();
    assert_eq!(store.original_name(preferred), Some("D_INTROA"));
    assert_eq!(store.original_name(standard), Some("D_INTRO"));

    let store = store_with(&[("D_INTRO", b"fallback")]);
    let fallback = store.find_music(name("D_INTRO"), true).unwrap();
    assert_eq!(store.original_name(fallback), Some("D_INTRO"));
}

#[test]
fn chosen_music_override_is_returned_without_fallback_on_bad_content() {
    let mut store = store_with(&[("D_E3M2", b"base fallback")]);
    store
        .mount_wad_bytes("patch.wad", wad(&[("D_E3M2", b"broken replacement")]))
        .unwrap();
    let selected = store.find_level_music(name("E4M2")).unwrap();
    assert_eq!(store.original_name(selected), Some("D_E3M2"));
    assert_eq!(store.bytes(selected).unwrap(), b"broken replacement");
}

#[test]
fn a_map_entry_gives_a_map_its_song_and_par_time() {
    let mut store = ResourceStore::new();
    let maps = br#"
        map MAP01 { music = "A_SONG" partime = 90 }
        map MAP02 { music = "MISSING" partime = 0 }
    "#;
    let lumps: [(&str, &[u8]); 5] = [
        ("UMAPINFO", maps),
        ("DEHACKED", b"[PARS]\npar 1 40\npar 2 50\n"),
        ("D_MAP01", b"by its name"),
        ("A_SONG", b"by its entry"),
        ("D_STALKS", b"classic"),
    ];
    store.mount_wad_bytes("maps", wad(&lumps)).unwrap();
    let song = |map| {
        let id = store.find_level_music(LumpName::parse(map).unwrap());
        store.bytes(id.unwrap()).unwrap()
    };
    assert_eq!(song("MAP01"), b"by its entry");
    assert_eq!(song("MAP02"), b"classic");
    let game = store.game_definitions();
    assert_eq!(
        ["MAP01", "MAP02", "MAP03"].map(|map| game.par_seconds(map)),
        [Some(90), Some(50), Some(120)]
    );
}
