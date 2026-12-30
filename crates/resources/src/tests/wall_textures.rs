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

/// Whether a line of `special` finds a texture for its middle, `name`, which
/// is also a lump of `size` bytes.
fn middle_is_a_texture(special: u16, name: &str, size: usize) -> bool {
    middle_is_found(special, name, &[(name, &vec![7; size])])
}

/// Whether a line of `special` finds a texture for its middle, `name`, in a
/// WAD that starts with `lumps`.
fn middle_is_found(special: u16, name: &str, lumps: &[(&str, &[u8])]) -> bool {
    is_found(special, 20, name, lumps)
}

/// As [`middle_is_found`], for the name at byte `part` of the sidedef.
fn is_found(
    special: u16,
    part: usize,
    name: &str,
    lumps: &[(&str, &[u8])],
) -> bool {
    let linedef: Vec<_> = [0, 1, 0, special, 0, 0, u16::MAX]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut sidedef = [0; 30];
    for texture in [4, 12, 20] {
        sidedef[texture] = b'-';
    }
    sidedef[part..part + name.len()].copy_from_slice(name.as_bytes());
    let map: [(&str, &[u8]); 12] = [
        ("PLAYPAL", &[9; 768]),
        ("MAP01", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedef),
        ("SIDEDEFS", &sidedef),
        ("VERTEXES", &[0, 0, 0, 0, 64, 0, 0, 0]),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &[0; 26]),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ];
    let bytes = wad(&[lumps, &map].concat());
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("map.wad", bytes).unwrap();
    let (_, palette) = store.decode_game_palettes().unwrap();
    let map = store.load_map(LumpName::parse("MAP01").unwrap(), &palette);
    map.unwrap().textures.get(LumpName::parse(name).unwrap()).is_some()
}

#[test]
fn a_mixing_table_that_line_260_names_is_no_texture() {
    assert!(!middle_is_a_texture(260, "TRANS18", 65536));
    assert!(!middle_is_a_texture(260, "TRANMAP", 65536));
    // Pictures, though broken here, on either line.
    assert!(middle_is_a_texture(260, "GLASS", 100));
    assert!(middle_is_a_texture(1, "GLASS", 100));
}

#[test]
fn a_song_that_a_music_line_names_is_no_texture() {
    let song: &[(&str, &[u8])] = &[("D_SONG", &[7; 100])];
    let (upper, lower) = (4, 12);
    for special in [2057, 2068, 2087, 2098] {
        assert!(!is_found(special, upper, "D_SONG", song), "{special}");
        assert!(!is_found(special, lower, "D_SONG", song), "{special}");
        // The middle one names no song.
        assert!(middle_is_found(special, "D_SONG", song), "{special}");
    }
    assert!(is_found(2069, upper, "D_SONG", song));
}

#[test]
fn a_colormap_that_a_line_names_is_no_texture() {
    let picture = [7; 100];
    // The same name outside the markers is a picture, though broken here.
    let named = |special, marked| {
        let lumps: &[(&str, &[u8])] = if marked {
            &[
                ("REDMAP", &picture),
                ("C_START", b""),
                ("REDMAP", &[0; 8704]),
                ("C_END", b""),
            ]
        } else {
            &[("REDMAP", &picture)]
        };
        middle_is_found(special, "REDMAP", lumps)
    };
    assert!(!named(242, true));
    let marked: &[(&str, &[u8])] =
        &[("C_START", b""), ("REDMAP", &[0; 8704]), ("C_END", b"")];
    for special in [2075, 2081] {
        assert!(!is_found(special, 4, "REDMAP", marked));
        assert!(!is_found(special, 12, "REDMAP", marked));
    }
    assert!(named(242, false));
    assert!(named(1, true));
    assert!(!middle_is_a_texture(242, "WATERMAP", 100));
}
