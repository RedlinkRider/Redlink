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

#[test]
fn umapinfo_names_the_sky_of_a_map() {
    let mut store = ResourceStore::new();
    let first = br#"
        // skytexture = "NOSKY"
        MAP MAP01
        {
            levelname = "Elysium"
            skytexture = "OSKY50"
            intertext = "One", "two }"
        }
        map map02 { SkyTexture = "osky51" }
    "#;
    store.mount_wad_bytes("first", wad(&[("UMAPINFO", first)])).unwrap();
    let sky = |store: &ResourceStore, map| {
        store.map_sky(map).map(|name| name.as_str().to_owned())
    };
    assert_eq!(sky(&store, "MAP01").as_deref(), Some("OSKY50"));
    assert_eq!(sky(&store, "map02").as_deref(), Some("OSKY51"));
    assert_eq!(sky(&store, "MAP03"), None);

    // A later WAD's entry replaces the whole entry, and only that one.
    let second = br#"MAP MAP01 { levelname = "Other" }"#;
    store.mount_wad_bytes("second", wad(&[("UMAPINFO", second)])).unwrap();
    assert_eq!(sky(&store, "MAP01"), None);
    assert_eq!(sky(&store, "MAP02").as_deref(), Some("OSKY51"));
}

#[test]
fn umapinfo_names_maps_with_their_label() {
    let mut store = ResourceStore::new();
    let maps = br#"
        map map01 { levelname = "Elysium" }
        map MAP02 { levelname = "Bad Dream" label = "02" }
        map MAP03 { levelname = "Alone" label = clear }
        map MAP04 { label = clear }
    "#;
    let mapinfo = b"map MAP01 \"Hidden\" {} map MAP05 \"Shown\" {}";
    let lumps: [(&str, &[u8]); 2] = [("UMAPINFO", maps), ("MAPINFO", mapinfo)];
    store.mount_wad_bytes("first", wad(&lumps)).unwrap();
    let titles = |store: &ResourceStore| {
        ["map01", "MAP02", "MAP03", "MAP04", "MAP05"]
            .map(|map| store.map_title(map).unwrap_or_default())
    };
    let level_4 = "level 4: the focus";
    assert_eq!(
        titles(&store),
        ["MAP01: Elysium", "02: Bad Dream", "Alone", level_4, "Shown"]
    );

    // A later WAD wins, whichever lump it has.
    let second = b"map MAP01 \"Newer\" {} map MAP06 \"Other\" {}";
    store.mount_wad_bytes("second", wad(&[("MAPINFO", second)])).unwrap();
    assert_eq!(titles(&store)[..2], ["Newer", "02: Bad Dream"]);
    let third = br#"map MAP01 { levelname = "Newest" }"#;
    store.mount_wad_bytes("third", wad(&[("UMAPINFO", third)])).unwrap();
    assert_eq!(titles(&store)[0], "MAP01: Newest");
}

#[test]
fn episodes_of_umapinfo_add_up_until_a_wad_clears_them() {
    let with_maps = |maps: &[&str], umapinfo: &str| {
        let mut lumps: Vec<(&str, &[u8])> = Vec::new();
        for map in maps {
            lumps.push((map, b""));
            let data = ["THINGS", "LINEDEFS", "SIDEDEFS", "VERTEXES"];
            lumps.extend(data.map(|name| (name, &b""[..])));
            lumps.push(("SECTORS", b""));
        }
        lumps.push(("UMAPINFO", umapinfo.as_bytes()));
        wad(&lumps)
    };
    let mut store = ResourceStore::new();
    let mut mount = |name: &str, maps: &[&str], umapinfo: &str| {
        store.mount_wad_bytes(name, with_maps(maps, umapinfo)).unwrap();
        let list = store.game_definitions().episodes();
        let names = list
            .added
            .iter()
            .map(|(map, episode)| format!("{map} {}", episode.name));
        (list.drops_original, names.collect::<Vec<_>>())
    };
    // No WAD has the map of the last one.
    let first = r#"
        map MAP01 { episode = "A", "One" }
        map MAP02 { episode = "B", "Two" }
        map MAP09 { episode = "C", "Lost" }
    "#;
    let (drops, names) = mount("first", &["MAP01", "MAP02"], first);
    assert!(!drops);
    assert_eq!(names, ["MAP01 One", "MAP02 Two"]);

    // A new entry for a map keeps the row that an earlier one added.
    let second = r#"map MAP01 { music = "D_ONE" }
                    map MAP03 { episode = "D", "Three" }"#;
    let (_, names) = mount("second", &["MAP03"], second);
    assert_eq!(names, ["MAP01 One", "MAP02 Two", "MAP03 Three"]);

    let third = r#"map MAP02 { episode = clear episode = "E", "New" }"#;
    let (drops, names) = mount("third", &["MAP02"], third);
    assert!(drops);
    assert_eq!(names, ["MAP02 New"]);
}
