use super::*;

#[test]
fn colormap_decodes_every_table_and_rejects_a_short_lump() {
    let mut bytes = Vec::new();
    for table in 0..34_u8 {
        bytes.extend((0..=255_u8).map(|index| index.wrapping_add(table)));
    }
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("maps.wad", wad(&[("COLORMAP", &bytes)])).unwrap();
    let name = LumpName::parse("COLORMAP").unwrap();
    let id = store.find(Namespace::Global, name).unwrap();
    let colormaps = store.decode_colormaps(id).unwrap();
    assert_eq!(colormaps.maps().len(), 34);
    assert_eq!(colormaps.maps()[0][7], 7);
    assert_eq!(colormaps.maps()[33][250], 27);

    let mut short = ResourceStore::new();
    short
        .mount_wad_bytes("short.wad", wad(&[("COLORMAP", &bytes[..4096])]))
        .unwrap();
    let id = short.find(Namespace::Global, name).unwrap();
    let error = short.decode_colormaps(id).unwrap_err().to_string();
    assert!(error.contains("COLORMAP") && error.contains("short.wad"));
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
fn colormap_ignores_bytes_after_the_last_whole_map() {
    let decode = |colormap: &[u8]| {
        let mut store = ResourceStore::new();
        store
            .mount_wad_bytes("maps.wad", wad(&[("COLORMAP", colormap)]))
            .unwrap();
        let name = LumpName::parse("COLORMAP").unwrap();
        let id = store.find(Namespace::Global, name).unwrap();
        store.decode_colormaps(id)
    };
    let mut colormap = vec![0; 34 * 256 + 72];
    colormap[33 * 256] = 7;
    let maps = decode(&colormap).unwrap();
    assert_eq!(maps.maps().len(), 34);
    assert_eq!(maps.maps()[33][0], 7);
    assert!(decode(&[0; 8191]).is_err());
}

#[test]
fn playpal_ignores_bytes_after_the_last_whole_palette() {
    let decode = |playpal: &[u8]| {
        let mut store = ResourceStore::new();
        store
            .mount_wad_bytes("colors.wad", wad(&[("PLAYPAL", playpal)]))
            .unwrap();
        let name = LumpName::parse("PLAYPAL").unwrap();
        let id = store.find(Namespace::Global, name).unwrap();
        store.decode_palette_set(id)
    };
    let mut playpal = vec![0; 2 * 768 + 72];
    playpal[768..771].copy_from_slice(&[4, 5, 6]);
    let palettes = decode(&playpal).unwrap();
    assert_eq!(palettes.palettes().len(), 2);
    assert_eq!(palettes.palettes()[1].color(0), [4, 5, 6]);
    assert!(decode(&[0; 767]).is_err());
}

#[test]
fn the_game_palettes_and_colormaps_are_found_by_name() {
    use redlink_definitions::CompatibilityProfile;

    let mut store = ResourceStore::new();
    let base = store
        .mount_wad_bytes("base.wad", wad(&[("PLAYPAL", &[7; 768])]))
        .unwrap();
    let (palettes, palette) = store.decode_game_palettes().unwrap();
    assert_eq!(palettes.palettes().len(), 1);
    assert_eq!(palette.color(0), [7, 7, 7]);

    let error = store.decode_game_colormaps().unwrap_err();
    assert!(matches!(error, ResourceError::MissingRequiredLump("COLORMAP")));
    assert_eq!(
        store
            .decode_animated_definitions(CompatibilityProfile::new(
                redlink_definitions::GameFamily::Doom,
                redlink_definitions::CompatLevel::Boom,
            ))
            .unwrap(),
        None
    );
    assert!(matches!(
        store.require_iwad_profile(base),
        Err(ResourceError::UnsupportedIwad(source)) if source == "base.wad"
    ));
}

/// A palette index drawn by table 0, 32 and 33 of the colormap `name`, among
/// 34 of the game. Index 1 is red, 2 dark green, 3 a gray, and 4 bright green.
fn named(name: &str, lumps: &[(&str, &[u8])]) -> Option<[u8; 3]> {
    let mut colors = [0; 768];
    colors[3..15]
        .copy_from_slice(&[255, 0, 0, 40, 90, 40, 128, 128, 128, 0, 255, 0]);
    let mut game: Vec<_> = (0..34).flat_map(|_| 0..=u8::MAX).collect();
    game[32 * 256 + 1] = 3;
    let mut all = vec![("PLAYPAL", &colors[..]), ("COLORMAP", &game[..])];
    all.extend(lumps);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("maps.wad", wad(&all)).unwrap();
    let (_, palette) = store.decode_game_palettes().unwrap();
    let game = store.decode_game_colormaps().unwrap();
    let name = LumpName::parse(name).unwrap();
    let named = store.named_colormap(name, &palette, &game)?;
    assert_eq!(named.maps().len(), 34);
    Some([0, 32, 33].map(|table| named.maps()[table][1]))
}

#[test]
fn a_map_finds_colormaps_by_their_names() {
    let lump = [7; 33 * 256 + 5];
    let marked: [(&str, &[u8]); 3] =
        [("C_START", b""), ("REDMAP", &lump), ("C_END", b"")];
    // The last table is missing, so it is the game's.
    assert_eq!(named("REDMAP", &marked), Some([7, 7, 1]));
    assert_eq!(named("REDMAP", &[("REDMAP", &lump)]), None);
    assert_eq!(named("COLORMAP", &marked), None);
}

#[test]
fn watermap_is_a_green_tint_unless_a_wad_brings_one() {
    // Red turns to the dull green, except in the tables that are no light.
    assert_eq!(named("WATERMAP", &[]), Some([2, 3, 1]));
    let own: [(&str, &[u8]); 3] =
        [("C_START", b""), ("WATERMAP", &[4; 34 * 256]), ("C_END", b"")];
    assert_eq!(named("WATERMAP", &own), Some([4, 4, 4]));
}
