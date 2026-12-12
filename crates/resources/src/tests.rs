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

fn classic_map(name: &str, vertexes: &[u8]) -> Vec<u8> {
    classic_map_with_things(name, vertexes, &[])
}

fn classic_map_with_things(
    name: &str,
    vertexes: &[u8],
    things: &[u8],
) -> Vec<u8> {
    wad(&[
        (name, b""),
        ("THINGS", things),
        ("LINEDEFS", b""),
        ("SIDEDEFS", b""),
        ("VERTEXES", vertexes),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", b""),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ])
}

fn one_pixel_picture(index: u8) -> Vec<u8> {
    vec![1, 0, 1, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 1, 0, index, 0, 0xFF]
}

fn picture_with_columns(height: u16, columns: &[&[(u8, u8, u8)]]) -> Vec<u8> {
    let width = u16::try_from(columns.len()).unwrap();
    let mut bytes = width.to_le_bytes().to_vec();
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    let table_size = bytes.len() + columns.len() * 4;
    let mut post_data = Vec::new();
    for posts in columns {
        let offset = i32::try_from(table_size + post_data.len()).unwrap();
        bytes.extend_from_slice(&offset.to_le_bytes());
        for &(top, length, pixel) in *posts {
            post_data.extend_from_slice(&[top, length, 0]);
            post_data.extend(std::iter::repeat_n(pixel, usize::from(length)));
            post_data.push(0);
        }
        post_data.push(0xFF);
    }
    bytes.extend(post_data);
    bytes
}

fn picture_with_posts(height: u16, posts: &[(u8, u8, u8)]) -> Vec<u8> {
    picture_with_columns(height, &[posts])
}

fn pnames(name: &str) -> Vec<u8> {
    let mut bytes = 1_i32.to_le_bytes().to_vec();
    let mut encoded = [0; 8];
    encoded[..name.len()].copy_from_slice(name.as_bytes());
    bytes.extend_from_slice(&encoded);
    bytes
}

fn texture_x(name: &str, width: i16) -> Vec<u8> {
    texture_x_with_size(name, width, 1)
}

fn texture_x_with_size(name: &str, width: i16, height: i16) -> Vec<u8> {
    let mut bytes = 1_i32.to_le_bytes().to_vec();
    bytes.extend_from_slice(&8_i32.to_le_bytes());
    let mut encoded = [0; 8];
    encoded[..name.len()].copy_from_slice(name.as_bytes());
    bytes.extend_from_slice(&encoded);
    bytes.extend_from_slice(&0_i32.to_le_bytes());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&0_i32.to_le_bytes());
    bytes.extend_from_slice(&1_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes.extend_from_slice(&0_i16.to_le_bytes());
    bytes
}

#[test]
fn tall_patch_posts_extend_through_all_declared_rows() {
    let tall_column =
        [(0, 254, 1), (254, 0, 0), (0, 254, 2), (254, 0, 0), (0, 4, 3)];
    let short_column = [(0, 254, 4)];
    let increasing_column = [(50, 1, 6), (100, 1, 7)];
    let patch = picture_with_columns(
        512,
        &[&tall_column, &short_column, &increasing_column],
    );
    let definitions = texture_x_with_size("TALLWALL", 3, 512);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "tall-patch.wad",
            wad(&[
                ("PNAMES", &pnames("PATCHA")),
                ("TEXTURE1", &definitions),
                ("P_START", b""),
                ("PATCHA", &patch),
                ("P_END", b""),
            ]),
        )
        .unwrap();

    let patch_id = store
        .find(Namespace::Patches, LumpName::parse("PATCHA").unwrap())
        .unwrap();
    let image = store.decode_picture(patch_id).unwrap();
    assert_eq!((image.width, image.height), (3, 512));
    for (row, tall_pixel) in
        [(0, 1), (253, 1), (254, 2), (507, 2), (508, 3), (511, 3)]
    {
        let tall_column = row * 3;
        assert_eq!(
            image.pixels[tall_column], tall_pixel,
            "row {row}, column 0"
        );
        assert_eq!(image.coverage[tall_column], 255, "row {row}, column 0");
    }
    for row in [0, 253] {
        let short_column = row * 3 + 1;
        assert_eq!(image.pixels[short_column], 4, "row {row}, column 1");
        assert_eq!(image.coverage[short_column], 255, "row {row}, column 1");
    }
    assert_eq!(image.coverage[254 * 3 + 1], 0);
    assert_eq!(image.coverage[511 * 3 + 1], 0);
    assert_eq!(image.pixels[50 * 3 + 2], 6);
    assert_eq!(image.pixels[100 * 3 + 2], 7);
    assert_eq!(image.coverage[150 * 3 + 2], 0);

    let catalog = store.decode_wall_textures().unwrap();
    let texture = catalog.get(LumpName::parse("TALLWALL").unwrap()).unwrap();
    assert_eq!(
        texture.coverage.iter().filter(|&&alpha| alpha != 0).count(),
        768
    );
    assert_eq!(texture.pixels[511 * 3], 3);
    assert_eq!(texture.coverage[511 * 3 + 1], 0);
}

#[test]
fn height_256_tall_patch_can_address_the_last_row() {
    let patch = picture_with_posts(256, &[(254, 1, 7), (1, 1, 9)]);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("height-256.wad", wad(&[("PATCHA", &patch)]))
        .unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("PATCHA").unwrap())
        .unwrap();

    let image = store.decode_picture(id).unwrap();
    assert_eq!(image.pixels[255], 9);
    assert_eq!(image.coverage[255], 255);
}

#[test]
fn pictures_at_most_255_rows_keep_absolute_post_positions() {
    let patch = picture_with_posts(255, &[(200, 1, 7), (0, 1, 9)]);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("classic-posts.wad", wad(&[("PATCHA", &patch)]))
        .unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("PATCHA").unwrap())
        .unwrap();

    let image = store.decode_picture(id).unwrap();
    assert_eq!(image.pixels[0], 9);
    assert_eq!(image.pixels[200], 7);
}

#[test]
fn tall_patch_resolved_posts_outside_height_fail_with_context() {
    let patch = picture_with_posts(256, &[(200, 1, 7), (100, 1, 9)]);
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("broken-tall-patch.wad", wad(&[("PATCHA", &patch)]))
        .unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("PATCHA").unwrap())
        .unwrap();

    let error = store.decode_picture(id).unwrap_err().to_string();
    assert!(error.contains("PATCHA"));
    assert!(error.contains("broken-tall-patch.wad"));
    assert!(error.contains("column 0 resolved post at row 300"));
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
fn picture_decoding_accepts_truecolor_png_with_an_explicit_palette() {
    let mut palette = vec![0; 768];
    palette[15..18].copy_from_slice(&[200, 30, 40]);
    let mut png_bytes = Vec::new();
    {
        let mut encoder = ::png::Encoder::new(&mut png_bytes, 1, 1);
        encoder.set_color(::png::ColorType::Rgb);
        encoder.set_depth(::png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[200, 30, 40]).unwrap();
    }
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "png-picture.wad",
            wad(&[("PLAYPAL", &palette), ("SKY1", &png_bytes)]),
        )
        .unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("SKY1").unwrap())
        .unwrap();

    let palette_id = store
        .find(Namespace::Global, LumpName::parse("PLAYPAL").unwrap())
        .unwrap();
    let palettes = store.decode_palette_set(palette_id).unwrap();
    let image =
        store.decode_picture_with_palette(id, &palettes.palettes()[0]).unwrap();
    assert_eq!((image.width, image.height), (1, 1));
    assert_eq!(image.pixels, [5]);
    assert_eq!(image.coverage, [255]);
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
fn later_mount_replaces_a_complete_map_group() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("base.wad", classic_map("E1M1", &[1, 0, 2, 0]))
        .unwrap();
    let replacement = store
        .mount_wad_bytes(
            "episode.wad",
            classic_map("E1M1", &[3, 0, 4, 0, 5, 0, 6, 0]),
        )
        .unwrap();

    let id = store.find_map(LumpName::parse("e1m1").unwrap()).unwrap();
    let map = store.decode_map(id).unwrap();
    assert_eq!(id.mount(), replacement);
    assert_eq!(map.name(), "E1M1");
    assert_eq!(map.format(), MapFormat::Doom);
    assert_eq!(map.vertex_count(), 2);
    assert_eq!(map.linedef_count(), 0);
    assert_eq!(map.sector_count(), 0);
    assert_eq!(map.thing_count(), 0);
}

#[test]
fn decoded_map_things_preserve_normalized_spawn_flags() {
    let mut thing = Vec::new();
    thing.extend_from_slice(&12_i16.to_le_bytes());
    thing.extend_from_slice(&(-7_i16).to_le_bytes());
    thing.extend_from_slice(&90_u16.to_le_bytes());
    thing.extend_from_slice(&3001_u16.to_le_bytes());
    thing.extend_from_slice(&0x0019_u16.to_le_bytes());
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes(
            "thing-flags.wad",
            classic_map_with_things("E1M1", &[0, 0, 64, 0], &thing),
        )
        .unwrap();
    let map = store
        .decode_map(store.find_map(LumpName::parse("E1M1").unwrap()).unwrap())
        .unwrap();

    let decoded: Vec<_> = map.things().collect();
    assert_eq!(decoded.len(), 1);
    assert_eq!(decoded[0].x, 12.0);
    assert_eq!(decoded[0].y, -7.0);
    assert_eq!(decoded[0].angle, 90);
    assert_eq!(decoded[0].type_id, 3001);
    assert_eq!(decoded[0].flags, 0x0019);
}

#[test]
fn map_data_is_not_merged_across_mounts() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("base.wad", classic_map("E1M1", &[1, 0, 2, 0]))
        .unwrap();
    store
        .mount_wad_bytes("other.wad", classic_map("E1M2", &[3, 0, 4, 0]))
        .unwrap();

    let first = store
        .decode_map(store.find_map(LumpName::parse("E1M1").unwrap()).unwrap())
        .unwrap();
    let second = store
        .decode_map(store.find_map(LumpName::parse("E1M2").unwrap()).unwrap())
        .unwrap();
    assert_eq!(first.name(), "E1M1");
    assert_eq!(second.name(), "E1M2");
    let names = store.map_names();
    let names: Vec<_> = names.iter().map(LumpName::as_str).collect();
    assert_eq!(names, ["E1M1", "E1M2"]);
}

#[test]
fn malformed_map_errors_identify_its_source_and_marker() {
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("broken-map.wad", classic_map("MAP01", &[0]))
        .unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();

    let error = store.decode_map(id).unwrap_err().to_string();
    assert!(error.contains("map MAP01"));
    assert!(error.contains("entry 0"));
    assert!(error.contains("broken-map.wad"));
    assert!(error.contains("VERTEXES"));
}

#[test]
fn binary_line_and_sector_tags_above_i16_max_still_match() {
    // Classic engines compare the raw 16-bit tag fields, so a line and a
    // sector that both store 0xFFFF or 0x8001 select each other.
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    let mut linedefs = Vec::new();
    for tag in [0xFFFF_u16, 0x8001, 7] {
        linedefs.extend_from_slice(&[0, 0, 1, 0, 0, 0, 63, 0]);
        linedefs.extend_from_slice(&tag.to_le_bytes());
        linedefs.extend_from_slice(&[0, 0, 0xFF, 0xFF]);
    }
    let mut sectors = Vec::new();
    for tag in [0xFFFF_u16, 0x8001, 7] {
        let mut sector = [0; 26];
        sector[24..26].copy_from_slice(&tag.to_le_bytes());
        sectors.extend_from_slice(&sector);
    }
    let bytes = wad(&[
        ("MAP01", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &[0; 30]),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sectors),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("map.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
    let map = store.decode_map(id).unwrap();

    let line_tags: Vec<_> = map.linedefs().map(|line| line.tag).collect();
    let sector_tags: Vec<_> = map.sectors().map(|sector| sector.tag).collect();
    assert_eq!(line_tags, sector_tags);
    assert_eq!(line_tags, [0xFFFF, 0x8001, 7]);
}

#[test]
fn decoded_map_preserves_wall_material_metadata() {
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    // Special 117 (turbo door) with sector tag 9.
    let linedefs = [0, 0, 1, 0, 0x18, 0, 117, 0, 9, 0, 0, 0, 0xFF, 0xFF];
    let mut sidedef = vec![0; 30];
    sidedef[0..2].copy_from_slice(&12_i16.to_le_bytes());
    sidedef[2..4].copy_from_slice(&(-7_i16).to_le_bytes());
    sidedef[4..9].copy_from_slice(b"UPPER");
    sidedef[12..17].copy_from_slice(b"LOWER");
    sidedef[20..26].copy_from_slice(b"MIDDLE");
    let mut sector = vec![0; 26];
    sector[20..22].copy_from_slice(&144_i16.to_le_bytes());
    sector[22..24].copy_from_slice(&9_i16.to_le_bytes());
    sector[24..26].copy_from_slice(&7_i16.to_le_bytes());
    let bytes = wad(&[
        ("MAP01", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedef),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sector),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("map.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
    let map = store.decode_map(id).unwrap();
    let line = map.linedefs().next().unwrap();
    let side = map.sidedefs().next().unwrap();

    assert_eq!(line.flags, 0x18);
    assert_eq!((line.special, line.tag), (117, 9));
    let sector = map.sectors().next().unwrap();
    assert_eq!((sector.special, sector.tag), (9, 7));
    assert_eq!(sector.light_level, 144);
    assert!(!map.is_strife());
    assert_eq!((side.x_offset, side.y_offset), (12, -7));
    assert_eq!(side.upper.unwrap().as_str(), "UPPER");
    assert_eq!(side.lower.unwrap().as_str(), "LOWER");
    assert_eq!(side.middle.unwrap().as_str(), "MIDDLE");
}

#[test]
fn malformed_optional_blockmap_does_not_reject_map_geometry() {
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    let linedefs = [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF];
    let sidedef = vec![0; 30];
    let sector = vec![0; 26];
    let mut blockmap = Vec::new();
    for word in [0_i16, 0, 1, 1, 5, 0, -23_592, -1] {
        blockmap.extend_from_slice(&word.to_le_bytes());
    }
    let bytes = wad(&[
        ("MAP29", b""),
        ("THINGS", b""),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedef),
        ("VERTEXES", &vertices),
        ("SEGS", b""),
        ("SSECTORS", b""),
        ("NODES", b""),
        ("SECTORS", &sector),
        ("REJECT", b""),
        ("BLOCKMAP", &blockmap),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("large-map.wad", bytes).unwrap();
    let id = store.find_map(LumpName::parse("MAP29").unwrap()).unwrap();

    let map = store.decode_map(id).unwrap();
    assert_eq!(map.linedefs().count(), 1);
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

/// A NUL-padded nine-byte name field of a Boom definition lump.
fn definition_name(name: &str) -> [u8; 9] {
    let mut field = [0; 9];
    field[..name.len()].copy_from_slice(name.as_bytes());
    field
}

fn animated_record(kind: u8, last: &str, first: &str, tics: i32) -> Vec<u8> {
    let mut record = vec![kind];
    record.extend_from_slice(&definition_name(last));
    record.extend_from_slice(&definition_name(first));
    record.extend_from_slice(&tics.to_le_bytes());
    record
}

fn switch_record(first: &str, second: &str, game_version: i16) -> Vec<u8> {
    let mut record = definition_name(first).to_vec();
    record.extend_from_slice(&definition_name(second));
    record.extend_from_slice(&game_version.to_le_bytes());
    record
}

fn definition_store(name: &str, bytes: &[u8]) -> (ResourceStore, ResourceId) {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("boom.wad", wad(&[(name, bytes)])).unwrap();
    let id =
        store.find(Namespace::Global, LumpName::parse(name).unwrap()).unwrap();
    (store, id)
}

#[test]
fn animated_lump_decodes_ranges_until_its_end_marker() {
    let mut bytes = animated_record(0, "NUKAGE3", "NUKAGE1", 8);
    // Any nonzero kind is a wall texture; later tools set hint bits.
    bytes.extend(animated_record(2, "wfall4", "wfall1", 2));
    bytes.push(0xFF);
    // Anything after the end marker is ignored.
    bytes.extend(animated_record(0, "IGNORED2", "IGNORED1", 8));
    let (store, id) = definition_store("ANIMATED", &bytes);
    let name = |name| LumpName::parse(name).unwrap();

    assert_eq!(
        store.decode_animated(id).unwrap(),
        [
            AnimatedDefinition {
                wall_texture: false,
                first: name("NUKAGE1"),
                last: name("NUKAGE3"),
                tics: 8,
            },
            AnimatedDefinition {
                wall_texture: true,
                first: name("WFALL1"),
                last: name("WFALL4"),
                tics: 2,
            },
        ]
    );
}

#[test]
fn switches_lump_decodes_pairs_until_its_end_record() {
    let mut bytes = switch_record("SW1BRCOM", "SW2BRCOM", 1);
    bytes.extend(switch_record("ZTARSWT1", "ZTARSWT2", 3));
    bytes.extend(switch_record("", "", 0));
    let (store, id) = definition_store("SWITCHES", &bytes);
    let name = |name| LumpName::parse(name).unwrap();

    assert_eq!(
        store.decode_switches(id).unwrap(),
        [
            SwitchDefinition {
                textures: [name("SW1BRCOM"), name("SW2BRCOM")],
                game_version: 1,
            },
            SwitchDefinition {
                textures: [name("ZTARSWT1"), name("ZTARSWT2")],
                game_version: 3,
            },
        ]
    );
}

#[test]
fn malformed_definition_lumps_are_errors_that_name_the_lump() {
    let unterminated = animated_record(0, "NUKAGE3", "NUKAGE1", 8);
    let mut truncated = unterminated.clone();
    truncated.extend_from_slice(&[1, b'A', b'B']);
    for bytes in [&unterminated[..], &truncated[..], &[][..]] {
        let (store, id) = definition_store("ANIMATED", bytes);
        let error = store.decode_animated(id).unwrap_err().to_string();
        assert!(error.contains("ANIMATED") && error.contains("boom.wad"));
    }

    // Both lumps refuse more records than any real lump holds.
    let mut flood = animated_record(0, "NUKAGE3", "NUKAGE1", 8).repeat(4097);
    flood.push(0xFF);
    let (store, id) = definition_store("ANIMATED", &flood);
    assert!(
        store.decode_animated(id).unwrap_err().to_string().contains("4096")
    );
    let mut flood = switch_record("SW1BRCOM", "SW2BRCOM", 1).repeat(4097);
    flood.extend(switch_record("", "", 0));
    let (store, id) = definition_store("SWITCHES", &flood);
    assert!(
        store.decode_switches(id).unwrap_err().to_string().contains("4096")
    );

    let missing_end = switch_record("SW1BRCOM", "SW2BRCOM", 1);
    let mut short = missing_end.clone();
    short.extend_from_slice(b"SW1");
    for bytes in [&missing_end[..], &short[..], &[][..]] {
        let (store, id) = definition_store("SWITCHES", bytes);
        let error = store.decode_switches(id).unwrap_err().to_string();
        assert!(error.contains("SWITCHES") && error.contains("boom.wad"));
    }
}

#[test]
fn thin_bsp_strip_stops_at_its_authored_end_walls() {
    // The top and bottom BSP branches leave a one-unit band. Its leaf segs
    // and child box cover x=0..8, but the original path has no X partitions.
    let vertices: Vec<_> = [[0_i16, 0], [8, 0], [8, 8], [0, 8], [1, 1], [7, 1]]
        .into_iter()
        .flatten()
        .flat_map(i16::to_le_bytes)
        .collect();
    let linedefs: Vec<_> = [
        [0_u16, 1, 4, 0, 0, 0, 1],
        [1, 2, 4, 0, 0, 0, 1],
        [3, 0, 4, 0, 0, 0, 1],
        [5, 4, 4, 0, 0, 2, 1],
    ]
    .into_iter()
    .flatten()
    .flat_map(u16::to_le_bytes)
    .collect();
    let segs: Vec<_> = [
        [1_u16, 0, 0, 0, 1, 0],
        [4, 5, 0, 3, 1, 0],
        [0, 1, 0, 0, 0, 0],
        [5, 4, 0, 3, 0, 0],
    ]
    .into_iter()
    .flatten()
    .flat_map(u16::to_le_bytes)
    .collect();
    let mut sidedefs = [0; 90];
    sidedefs[58] = 1;
    sidedefs[88] = 2;

    for right in [8, 9] {
        let nodes: Vec<_> = [
            [0_u16, 0, 8, 0, 0, 0, 0, 8, 1, 0, 0, right, 0x8001, 0x8000],
            [0, 1, 8, 0, 1, 0, 0, 8, 8, 1, 0, 8, 0, 0x8002],
        ]
        .into_iter()
        .flatten()
        .flat_map(u16::to_le_bytes)
        .collect();
        let data = wad(&[
            ("MAP01", b""),
            ("THINGS", b""),
            ("LINEDEFS", &linedefs),
            ("SIDEDEFS", &sidedefs),
            ("VERTEXES", &vertices),
            ("SEGS", &segs),
            ("SSECTORS", &[2, 0, 0, 0, 1, 0, 2, 0, 1, 0, 3, 0]),
            ("NODES", &nodes),
            ("SECTORS", &[0; 78]),
            ("REJECT", b""),
            ("BLOCKMAP", b""),
        ]);
        let mut store = ResourceStore::new();
        store.mount_wad_bytes("strip.wad", data).unwrap();
        let id = store.find_map(LumpName::parse("MAP01").unwrap()).unwrap();
        let map = store.decode_map(id).unwrap();

        let nodes: Vec<_> = map.nodes().collect();
        let leaf_at = |x: f64| {
            let mut child = MapNodeChild::Node(nodes.len() - 1);
            while let MapNodeChild::Node(index) = child {
                let node = nodes[index];
                let side = (x - f64::from(node.x)) * f64::from(node.dy)
                    - (0.5 - f64::from(node.y)) * f64::from(node.dx);
                child = if side >= 0.0 { node.right } else { node.left };
            }
            child
        };
        assert_eq!(leaf_at(4.0), MapNodeChild::Subsector(0));
        if right == 8 {
            assert_eq!(leaf_at(-6.0), MapNodeChild::Subsector(4));
            assert_eq!(leaf_at(13.0), MapNodeChild::Subsector(3));
            assert_eq!(
                map.segs()
                    .skip(4)
                    .map(|seg| (seg.linedef, seg.direction))
                    .collect::<Vec<_>>(),
                [(Some(1), 0), (Some(2), 0)]
            );
        } else {
            assert_eq!(leaf_at(-6.0), MapNodeChild::Subsector(0));
            assert_eq!(leaf_at(13.0), MapNodeChild::Subsector(0));
            assert_eq!(map.subsectors().len(), 3);
        }
    }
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
            .decode_texture_definitions(CompatibilityProfile::new(
                redlink_definitions::GameFamily::Doom,
                redlink_definitions::CompatLevel::Boom,
            ))
            .unwrap(),
        (None, None)
    );
    assert!(matches!(
        store.require_iwad_profile(base),
        Err(ResourceError::UnsupportedIwad(source)) if source == "base.wad"
    ));
}
