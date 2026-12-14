use super::*;

#[test]
fn map_titles_fall_back_to_classic_defaults() {
    let store = ResourceStore::new();
    assert_eq!(store.map_title("e1m1").as_deref(), Some("E1M1: Hangar"));
    assert_eq!(store.map_title("map01").as_deref(), Some("level 1: entryway"));
    assert_eq!(store.map_title("MAP99"), None);
}

#[test]
fn map_titles_prefer_mounted_metadata() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "base",
            wad(&[
                (
                    "MAPINFO",
                    b"map MAP01 lookup TITLE1 {} map MAP02 lookup TITLE2 {}",
                ),
                ("LANGUAGE", b"TITLE1 = \"GameMission title\""),
                ("TITLE1", b"Hidden lump title"),
                ("TITLE2", b"Lump title"),
            ]),
        )
        .unwrap();
    assert_eq!(store.map_title("MAP01").as_deref(), Some("GameMission title"));
    assert_eq!(store.map_title("MAP02").as_deref(), Some("Lump title"));

    store
        .mount_wad_bytes(
            "patch",
            wad(&[("MAPINFO", b"map MAP01 \"Patch title\" {}")]),
        )
        .unwrap();
    assert_eq!(store.map_title("MAP01").as_deref(), Some("Patch title"));
    assert_eq!(
        store.map_title("MAP02").as_deref(),
        Some("level 2: underhalls")
    );
}

#[test]
fn final_doom_iwads_name_their_maps_with_their_own_titles() {
    let map = ["THINGS", "LINEDEFS", "SIDEDEFS", "VERTEXES", "SECTORS"];
    for (file_name, lump, title) in [
        ("base.wad", "REDTNT2", "level 1: system control"),
        ("base.wad", "CAMO1", "level 1: congo"),
        ("base.wad", "PLAYPAL", "level 1: entryway"),
        ("TNT.WAD", "PLAYPAL", "level 1: system control"),
        ("plutonia.wad", "PLAYPAL", "level 1: congo"),
    ] {
        let mut lumps: Vec<(&str, &[u8])> = Vec::new();
        for marker in ["MAP01", "MAP15", "MAP30"] {
            lumps.push((marker, b""));
            lumps.extend(map.map(|name| (name, &b""[..])));
        }
        lumps.extend([("PLAYPAL", &b""[..]), ("COLORMAP", b""), (lump, b"")]);
        let mut bytes = wad(&lumps);
        bytes[..4].copy_from_slice(b"IWAD");
        let mut store = ResourceStore::new();
        store.mount_wad_bytes(file_name, bytes).unwrap();
        assert!(store.base_iwad_profile().is_some(), "{file_name} {lump}");
        assert_eq!(store.map_title("MAP01").as_deref(), Some(title));
    }
}
