use super::*;

fn wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
    let directory_offset =
        12 + lumps.iter().map(|(_, bytes)| bytes.len()).sum::<usize>();
    bytes.extend_from_slice(&(directory_offset as i32).to_le_bytes());

    let mut offset = 12_i32;
    for (_, data) in lumps {
        bytes.extend_from_slice(data);
    }
    for (name, data) in lumps {
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
        let mut encoded_name = [0; 8];
        encoded_name[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&encoded_name);
        offset += data.len() as i32;
    }
    bytes
}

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
fn names_are_ascii_and_eight_bytes_or_less() {
    assert_eq!(LumpName::parse("titlepic").unwrap().as_str(), "TITLEPIC");
    assert!(matches!(
        LumpName::parse("TOO_LONG_"),
        Err(LumpNameError::TooLong { .. })
    ));
    assert_eq!(LumpName::parse("é"), Err(LumpNameError::NonAscii));
}

#[test]
fn latest_playpal_decodes_into_redlink_palettes() {
    let mut base_palette = vec![0; 768];
    base_palette[0..3].copy_from_slice(&[1, 2, 3]);
    let mut replacement_palette = vec![0; 768];
    replacement_palette[0..3].copy_from_slice(&[10, 20, 30]);
    replacement_palette[765..768].copy_from_slice(&[250, 251, 252]);

    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("base.wad", wad(&[("PLAYPAL", &base_palette)]))
        .unwrap();
    store
        .mount_wad_bytes(
            "colors.wad",
            wad(&[("PLAYPAL", &replacement_palette)]),
        )
        .unwrap();

    let id = store
        .find(Namespace::Global, LumpName::parse("PLAYPAL").unwrap())
        .unwrap();
    let palettes = store.decode_palette_set(id).unwrap();
    let palette = &palettes.palettes()[0];
    assert_eq!(palette.color(0), [10, 20, 30]);
    assert_eq!(palette.color(255), [250, 251, 252]);
}

#[test]
fn picture_decoding_preserves_offsets_and_transparency() {
    let picture = [
        1, 0, // width
        3, 0, // height
        0xFE, 0xFF, // left offset: -2
        4, 0, // top offset
        12, 0, 0, 0, // column offset
        1, 1, 0, 7, 0, 0xFF, // one pixel on row 1, then terminator
    ];
    let mut playpal = vec![0; 768];
    playpal[21..24].copy_from_slice(&[10, 20, 30]);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "picture.wad",
            wad(&[("PLAYPAL", &playpal), ("TITLEPIC", &picture)]),
        )
        .unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("TITLEPIC").unwrap())
        .unwrap();

    let image = store.decode_picture(id).unwrap();
    assert_eq!((image.width, image.height), (1, 3));
    assert_eq!((image.left_offset, image.top_offset), (-2, 4));
    assert_eq!(image.pixels, [0, 7, 0]);
    assert_eq!(image.coverage, [0, 255, 0]);

    let palette_id = store
        .find(Namespace::Global, LumpName::parse("PLAYPAL").unwrap())
        .unwrap();
    let palettes = store.decode_palette_set(palette_id).unwrap();
    let rgba = image.to_rgba(&palettes.palettes()[0]);
    assert_eq!(rgba.pixels, [0, 0, 0, 0, 10, 20, 30, 255, 0, 0, 0, 0]);
}

#[test]
fn flat_decoding_produces_an_opaque_64_by_64_image() {
    let flat = vec![42; 4096];
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "flat.wad",
            wad(&[("F_START", b""), ("FLOOR0_1", &flat), ("F_END", b"")]),
        )
        .unwrap();
    let id = store
        .find(Namespace::Flats, LumpName::parse("FLOOR0_1").unwrap())
        .unwrap();

    let image = store.decode_flat(id).unwrap();
    assert_eq!((image.width, image.height), (64, 64));
    assert!(image.pixels.iter().all(|pixel| *pixel == 42));
    assert!(image.coverage.iter().all(|coverage| *coverage == 255));
}

#[test]
fn graphics_decode_errors_identify_the_source_and_entry() {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("broken.wad", wad(&[("TITLEPIC", b"bad")])).unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("TITLEPIC").unwrap())
        .unwrap();

    let error = store.decode_picture(id).unwrap_err().to_string();
    assert!(error.contains("picture resource TITLEPIC"));
    assert!(error.contains("entry 0"));
    assert!(error.contains("broken.wad"));
}
