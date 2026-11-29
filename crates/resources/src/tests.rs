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
