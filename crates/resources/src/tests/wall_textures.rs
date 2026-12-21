use super::*;

pub(super) fn one_pixel_picture(index: u8) -> Vec<u8> {
    vec![1, 0, 1, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 1, 0, index, 0, 0xFF]
}

#[test]
fn wall_textures_resolve_patches_across_mounts() {
    let base_patch = one_pixel_picture(3);
    let replacement_patch = one_pixel_picture(9);
    let names = pnames("PATCHA");
    let definitions = texture_x("WALLA", 1);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "base.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &definitions),
                ("P_START", b""),
                ("PATCHA", &base_patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();
    store
        .mount_wad_bytes(
            "patch.wad",
            wad(&[
                ("P_START", b""),
                ("PATCHA", &replacement_patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();

    let catalog = store.decode_wall_textures().unwrap();
    assert_eq!(catalog.height(LumpName::parse("WALLA").unwrap()), Some(1));
    assert_eq!(catalog.first_height(), Some(1));
    assert_eq!(catalog.side_height(None), Some(1));
    let texture = catalog.get(LumpName::parse("WALLA").unwrap()).unwrap();
    assert_eq!(texture.pixels, [9]);
    assert_eq!(texture.coverage, [255]);
}

#[test]
fn textures_sharing_a_patch_both_compose_it() {
    let patch = one_pixel_picture(5);
    let names = pnames("PATCHA");
    let first = texture_x("WALLA", 1);
    let second = texture_x("WALLB", 1);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "shared.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &first),
                ("TEXTURE2", &second),
                ("P_START", b""),
                ("PATCHA", &patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();

    let catalog = store.decode_wall_textures().unwrap();
    for name in ["WALLA", "WALLB"] {
        let texture = catalog.get(LumpName::parse(name).unwrap()).unwrap();
        assert_eq!(texture.pixels, [5], "{name}");
    }
}

#[test]
fn a_texture_is_composed_once_and_then_reused() {
    let names = pnames("PATCHA");
    let definitions = texture_x("WALLA", 1);
    let patch = one_pixel_picture(4);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "once.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &definitions),
                ("P_START", b""),
                ("PATCHA", &patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();

    let catalog = store.decode_wall_textures().unwrap();
    let name = LumpName::parse("WALLA").unwrap();
    let first = catalog.get(name).unwrap();
    assert_eq!(first.pixels, [4]);
    assert!(std::ptr::eq(first, catalog.get(name).unwrap()));
    assert!(catalog.get(LumpName::parse("WALLB").unwrap()).is_none());
}

#[test]
fn a_malformed_patch_uses_an_opaque_diagnostic_texture() {
    let names = pnames("PATCHA");
    let definitions = texture_x("WALLA", 1);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "broken-patch.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &definitions),
                ("P_START", b""),
                ("PATCHA", b"bad"),
                ("P_END", b""),
            ]),
        )
        .unwrap();

    let catalog = store.decode_wall_textures().unwrap();
    let texture = catalog.get(LumpName::parse("WALLA").unwrap()).unwrap();
    assert_eq!((texture.width, texture.height), (1, 1));
    assert_eq!(texture.pixels, [u8::MAX]);
    assert_eq!(texture.coverage, [u8::MAX]);
}

#[test]
fn wall_patch_lookup_ignores_same_named_flats() {
    let patch = one_pixel_picture(11);
    let flat = vec![7; 64 * 64];
    let names = pnames("PATCHA");
    let definitions = texture_x("WALLA", 1);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "collision.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &definitions),
                ("P_START", b""),
                ("PATCHA", &patch),
                ("P_END", b""),
                ("F_START", b""),
                ("PATCHA", &flat),
                ("F_END", b""),
            ]),
        )
        .unwrap();

    let catalog = store.decode_wall_textures().unwrap();
    let texture = catalog.get(LumpName::parse("WALLA").unwrap()).unwrap();
    assert_eq!(texture.pixels, [11]);
}

#[test]
fn wall_textures_can_use_sprite_section_pictures() {
    let sprite_patch = one_pixel_picture(13);
    let names = pnames("SPRTA0");
    let definitions = texture_x("WALLA", 1);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "sprite-patch.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &definitions),
                ("S_START", b""),
                ("SPRTA0", &sprite_patch),
                ("S_END", b""),
            ]),
        )
        .unwrap();

    let catalog = store.decode_wall_textures().unwrap();
    assert_eq!(
        catalog.get(LumpName::parse("WALLA").unwrap()).unwrap().pixels,
        [13]
    );
}

#[test]
fn later_wall_texture_definitions_replace_earlier_ones() {
    let patch = one_pixel_picture(4);
    let names = pnames("PATCHA");
    let first = texture_x("WALLA", 1);
    let replacement = texture_x("WALLA", 2);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "base.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &first),
                ("P_START", b""),
                ("PATCHA", &patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();
    store
        .mount_wad_bytes("textures.wad", wad(&[("TEXTURE1", &replacement)]))
        .unwrap();

    let catalog = store.decode_wall_textures().unwrap();
    let texture = catalog.get(LumpName::parse("WALLA").unwrap()).unwrap();
    assert_eq!((texture.width, texture.height), (2, 1));
    assert_eq!(texture.pixels, [4, 0]);
    assert_eq!(texture.coverage, [255, 0]);
}

#[test]
fn texture_sequences_follow_definition_order_across_lumps_and_mounts() {
    let patch = one_pixel_picture(3);
    let names = pnames("PATCHA");
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "base.wad",
            wad(&[
                ("PNAMES", &names),
                ("TEXTURE1", &texture_x("FALL1", 1)),
                ("TEXTURE2", &texture_x("FALL2", 1)),
                ("P_START", b""),
                ("PATCHA", &patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();
    // A later mount redefines the first texture and adds a third.
    store
        .mount_wad_bytes(
            "more.wad",
            wad(&[
                ("TEXTURE1", &texture_x("FALL1", 2)),
                ("TEXTURE2", &texture_x("FALL3", 1)),
            ]),
        )
        .unwrap();
    let catalog = store.decode_wall_textures().unwrap();
    let name = |name| LumpName::parse(name).unwrap();
    let all = [name("FALL1"), name("FALL2"), name("FALL3")];

    assert_eq!(
        catalog.sequence(name("FALL1"), name("FALL3")),
        Some((0, &all[..]))
    );
    assert_eq!(
        catalog.sequence(name("FALL2"), name("FALL3")),
        Some((1, &all[1..]))
    );
    // The redefinition replaced the image but kept the position.
    assert_eq!(catalog.get(name("FALL1")).unwrap().width, 2);
    assert_eq!(catalog.sequence(name("FALL3"), name("FALL1")), None);
    assert_eq!(catalog.sequence(name("FALL1"), name("ABSENT")), None);
}
