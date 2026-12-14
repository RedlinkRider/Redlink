use super::*;

#[test]
fn sprite_rotations_follow_lump_names_and_mirror_second_halves() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "test",
            wad(&[
                ("S_START", b""),
                ("SKELA1D1", b"a"),
                ("SKELA2D8", b"b"),
                ("SKELD2", b"c"),
                ("TROOA0", b"d"),
                ("S_END", b""),
            ]),
        )
        .unwrap();
    let rotation = |sprite, frame, rotation| {
        store
            .sprite_rotation(sprite, frame, rotation)
            .map(|found| (found.lump.as_str().to_owned(), found.flipped))
    };
    assert_eq!(rotation("SKEL", 'A', 1), Some(("SKELA1D1".into(), false)));
    assert_eq!(rotation("SKEL", 'D', 1), Some(("SKELA1D1".into(), true)));
    assert_eq!(rotation("SKEL", 'D', 8), Some(("SKELA2D8".into(), true)));
    assert_eq!(rotation("SKEL", 'D', 2), Some(("SKELD2".into(), false)));
    assert_eq!(rotation("SKEL", 'A', 3), None);
    assert_eq!(rotation("TROO", 'A', 5), Some(("TROOA0".into(), false)));
}

#[test]
fn sprite_frames_past_z_keep_their_rotations() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "test",
            wad(&[
                ("S_START", b""),
                ("VILE[1", b"a"),
                ("VILE\\2\\8", b"b"),
                ("VILE]0", b"c"),
                ("VILE^1", b"d"),
                ("S_END", b""),
            ]),
        )
        .unwrap();
    let rotation = |frame, rotation| {
        store
            .sprite_rotation("VILE", frame, rotation)
            .map(|found| (found.lump.as_str().to_owned(), found.flipped))
    };
    assert_eq!(rotation('[', 1), Some(("VILE[1".into(), false)));
    assert_eq!(rotation('\\', 2), Some(("VILE\\2\\8".into(), false)));
    assert_eq!(rotation('\\', 8), Some(("VILE\\2\\8".into(), true)));
    assert_eq!(rotation(']', 5), Some(("VILE]0".into(), false)));
    assert_eq!(rotation('^', 1), None);
}

#[test]
fn the_newest_wad_wins_a_sprite_rotation_whatever_its_lump_name() {
    for (old, new, rotations) in [
        (vec!["TROOA2A8"], vec!["TROOA2", "TROOA8"], vec![2, 8]),
        (vec!["TROOA2", "TROOA8"], vec!["TROOA2A8"], vec![2, 8]),
        (vec!["TROOA1", "TROOA2A8"], vec!["TROOA0"], vec![1, 2, 8]),
        (vec!["TROOA0"], vec!["TROOA1", "TROOA2A8"], vec![1, 2, 8]),
    ] {
        let mut store = ResourceStore::new();
        for (file, names) in [("old.wad", &old), ("new.wad", &new)] {
            let mut lumps: Vec<(&str, &[u8])> = vec![("S_START", b"")];
            lumps.extend(names.iter().map(|name| (*name, &b"a"[..])));
            lumps.push(("S_END", b""));
            store.mount_wad_bytes(file, wad(&lumps)).unwrap();
        }
        for rotation in rotations {
            let found = store.sprite_rotation("TROO", 'A', rotation).unwrap();
            assert!(
                new.contains(&found.lump.as_str()),
                "{old:?} {new:?} {rotation}"
            );
        }
    }
}
