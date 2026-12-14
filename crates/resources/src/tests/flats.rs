use super::*;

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
fn flat_catalog_uses_later_mount_precedence() {
    let mut store = ResourceStore::new();
    let base = vec![1; 64 * 64];
    let replacement = vec![9; 64 * 64];
    store
        .mount_wad_bytes(
            "base.wad",
            wad(&[("F_START", b""), ("FLOOR0", &base), ("F_END", b"")]),
        )
        .unwrap();
    store
        .mount_wad_bytes(
            "patch.wad",
            wad(&[("F_START", b""), ("FLOOR0", &replacement), ("F_END", b"")]),
        )
        .unwrap();

    let catalog = store.decode_flats().unwrap();
    let image = catalog.get(LumpName::parse("FLOOR0").unwrap()).unwrap();
    assert_eq!(image.pixels[0], 9);
    assert_eq!((image.width, image.height), (64, 64));
}

#[test]
fn flat_catalog_ignores_empty_organizational_entries() {
    let flat = vec![5; 64 * 64];
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "organized.wad",
            wad(&[
                ("F_START", b""),
                ("\\QUAKE", b""),
                ("QFLAT01", &flat),
                ("F_END", b""),
            ]),
        )
        .unwrap();

    let catalog = store.decode_flats().unwrap();
    assert!(catalog.get(LumpName::parse("\\QUAKE").unwrap()).is_none());
    assert!(catalog.get(LumpName::parse("QFLAT01").unwrap()).is_some());
}

#[test]
fn numbered_flat_markers_are_not_decoded_as_flats() {
    let flat = vec![3; 64 * 64];
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "doom1-style.wad",
            wad(&[("F1_START", b""), ("FLOOR0", &flat), ("F1_END", b"")]),
        )
        .unwrap();

    let catalog = store.decode_flats().unwrap();
    assert!(catalog.get(LumpName::parse("F1_START").unwrap()).is_none());
    assert_eq!(
        catalog.get(LumpName::parse("FLOOR0").unwrap()).unwrap().pixels[0],
        3
    );
}

#[test]
fn flat_sequences_follow_directory_order() {
    let flat = vec![0; 64 * 64];
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "flats.wad",
            wad(&[
                ("F_START", b""),
                ("NUKAGE1", &flat),
                ("NUKAGE2", &flat),
                ("NUKAGE3", &flat),
                ("FLOOR0", &flat),
                ("F_END", b""),
            ]),
        )
        .unwrap();
    let catalog = store.decode_flats().unwrap();
    let name = |name| LumpName::parse(name).unwrap();

    assert_eq!(
        catalog.sequence(name("NUKAGE1"), name("NUKAGE3")),
        Some((0, &[name("NUKAGE1"), name("NUKAGE2"), name("NUKAGE3")][..]))
    );
    assert_eq!(
        catalog.sequence(name("FLOOR0"), name("FLOOR0")),
        Some((3, &[name("FLOOR0")][..]))
    );
    assert_eq!(catalog.sequence(name("NUKAGE3"), name("NUKAGE1")), None);
    // Classic flat numbers count nested markers and other lumps too.
    let mut nested = ResourceStore::new();
    nested
        .mount_wad_bytes(
            "nested.wad",
            wad(&[
                ("F_START", b""),
                ("F1_START", b""),
                ("FLOOR0", &flat),
                ("NUKAGE1", &flat),
                ("NUKAGE2", &flat),
                ("F1_END", b""),
                ("F_END", b""),
            ]),
        )
        .unwrap();
    let nested = nested.decode_flats().unwrap();
    assert_eq!(
        nested.sequence(name("NUKAGE1"), name("NUKAGE2")),
        Some((2, &[name("NUKAGE1"), name("NUKAGE2")][..]))
    );
    // Also when the last member is the one just before the first.
    assert_eq!(catalog.sequence(name("NUKAGE2"), name("NUKAGE1")), None);
}
