use super::*;

#[test]
fn later_mount_overrides_earlier_mount() {
    let mut store = ResourceStore::new();
    let first =
        store.mount_wad_bytes("base", wad(&[("TITLEPIC", b"base")])).unwrap();
    let second =
        store.mount_wad_bytes("patch", wad(&[("titlepic", b"patch")])).unwrap();
    let title = LumpName::parse("TITLEPIC").unwrap();

    let resource = store.find(Namespace::Global, title).unwrap();
    assert_eq!(resource.mount(), second);
    assert_eq!(store.bytes(resource).unwrap(), b"patch");
    assert_eq!(store.mount_source(first), Some("base"));
}

#[test]
fn marker_blocks_assign_namespaces() {
    let mut store = ResourceStore::new();
    let mount = store
        .mount_wad_bytes(
            "test",
            wad(&[("S_START", b""), ("TROOA1", b"sprite"), ("S_END", b"")]),
        )
        .unwrap();

    let sprite = store
        .find(Namespace::Sprites, LumpName::parse("trooa1").unwrap())
        .unwrap();
    assert_eq!(store.bytes(sprite).unwrap(), b"sprite");
    assert!(
        store
            .find(Namespace::Global, LumpName::parse("TROOA1").unwrap())
            .is_none()
    );

    let entries: Vec<_> = store.mount_entries(mount).unwrap().collect();
    assert_eq!(entries.len(), 3);
    assert_eq!(store.mount_kind(mount), Some(WadKind::Pwad));
    assert_eq!(store.original_name(entries[0]), Some("S_START"));
    assert_eq!(store.info(entries[1]).unwrap().namespace, Namespace::Sprites);
}

#[test]
fn high_resolution_pictures_do_not_replace_what_they_stand_for() {
    let mut store = ResourceStore::new();
    let lumps: &[(&str, &[u8])] = &[
        ("TITLEPIC", b"normal"),
        ("P_START", b""),
        ("BRICK", b"normal"),
        ("P_END", b""),
        ("HI_START", b""),
        ("TITLEPIC", b"large"),
        ("BRICK", b"large"),
        ("GRAYWALL", b"large"),
        ("HI_END", b""),
        ("AFTER", b"normal"),
    ];
    store.mount_wad_bytes("test", wad(lumps)).unwrap();
    let name = |name| LumpName::parse(name).unwrap();
    let bytes = |id: Option<ResourceId>| store.bytes(id.unwrap()).unwrap();

    for picture in ["TITLEPIC", "AFTER"] {
        let found = store.find(Namespace::Global, name(picture));
        assert_eq!(bytes(found), b"normal");
    }
    let large = store.find(Namespace::HighResolution, name("TITLEPIC"));
    assert_eq!(bytes(large), b"large");
    assert_eq!(bytes(store.find_latest_patch(name("BRICK"))), b"normal");
    // Nothing else has this name.
    assert_eq!(bytes(store.find_latest_patch(name("GRAYWALL"))), b"large");
}

#[test]
fn names_are_ascii_and_eight_bytes_or_less() {
    assert_eq!(LumpName::parse("titlepic").unwrap().as_str(), "TITLEPIC");
    assert!(matches!(
        LumpName::parse("TOO_LONG_"),
        Err(LumpNameError::TooLong { .. })
    ));
    assert_eq!(LumpName::parse("é"), Err(LumpNameError::NonAscii));
}

#[test]
fn numbered_ranges_nest_inside_an_enclosing_marker_range() {
    let flat = |value| vec![value; 64 * 64];
    let (first, between, second) = (flat(1), flat(2), flat(3));
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "iwad-style.wad",
            wad(&[
                ("F_START", b""),
                ("F1_START", b""),
                ("FIRST", &first),
                ("F1_END", b""),
                ("BETWEEN", &between),
                ("F2_START", b""),
                ("SECOND", &second),
                ("F2_END", b""),
                ("F_END", b""),
                ("AFTER", b"global"),
            ]),
        )
        .unwrap();

    let catalog = store.decode_flats().unwrap();
    for (name, value) in [("FIRST", 1), ("BETWEEN", 2), ("SECOND", 3)] {
        let name = LumpName::parse(name).unwrap();
        assert_eq!(catalog.get(name).unwrap().pixels[0], value);
    }
    // The enclosing end marker closes the range and resolves as no lump.
    for marker in ["F_END", "F1_END", "F2_START"] {
        let marker = LumpName::parse(marker).unwrap();
        assert!(store.find(Namespace::Global, marker).is_none());
        assert!(store.find(Namespace::Flats, marker).is_none());
    }
    assert!(
        store
            .find(Namespace::Global, LumpName::parse("AFTER").unwrap())
            .is_some()
    );
}

#[test]
fn mounted_wads_are_listed_with_file_name_and_checksum() {
    let mut store = ResourceStore::new();
    let (base, patch) = (wad(&[("A", b"1")]), wad(&[("A", b"2")]));
    store.mount_wad_bytes("wads/base.wad", base.clone()).unwrap();
    store.mount_wad_bytes("patch.wad", patch).unwrap();
    store.mount_wad_bytes("other/copy.wad", base).unwrap();
    let wads: Vec<_> = store.mounted_wads().collect();
    let names: Vec<_> = wads.iter().map(|wad| wad.file_name).collect();
    assert_eq!(names, ["base.wad", "patch.wad", "copy.wad"]);
    assert_eq!(wads[0].md5, wads[2].md5);
    assert_ne!(wads[0].md5, wads[1].md5);
}
