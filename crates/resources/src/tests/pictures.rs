use super::*;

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
fn picture_decoding_preserves_offsets_and_transparency() {
    let picture = [
        1, 0, // width
        3, 0, // height
        0xFE, 0xFF, // left offset: -2
        4, 0, // top offset
        12, 0, 0, 0, // column offset
        1, 1, 0, 7, 0, 0xFF, // one pixel on row 1, then terminator
    ];
    let mut store = ResourceStore::new();
    store
        .mount_wad_bytes("picture.wad", wad(&[("TITLEPIC", &picture)]))
        .unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("TITLEPIC").unwrap())
        .unwrap();

    let image = store.decode_picture(id).unwrap();
    assert_eq!((image.width, image.height), (1, 3));
    assert_eq!((image.left_offset, image.top_offset), (-2, 4));
    assert_eq!(image.pixels, [0, 7, 0]);
    assert_eq!(image.coverage, [0, 255, 0]);
}

/// A PNG of one row, with offsets if any are given.
fn png(pixels: &[[u8; 4]], offsets: Option<[i32; 2]>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let width = u32::try_from(pixels.len()).unwrap();
    let mut encoder = ::png::Encoder::new(&mut bytes, width, 1);
    encoder.set_color(::png::ColorType::Rgba);
    encoder.set_depth(::png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    if let Some([left, top]) = offsets {
        let data = [left.to_be_bytes(), top.to_be_bytes()].concat();
        writer.write_chunk(::png::chunk::ChunkType(*b"grAb"), &data).unwrap();
    }
    writer.write_image_data(pixels.as_flattened()).unwrap();
    writer.finish().unwrap();
    bytes
}

/// A palette whose only color besides black is [200, 30, 40], at index 5.
fn playpal() -> Vec<u8> {
    let mut palette = vec![0; 768];
    palette[15..18].copy_from_slice(&[200, 30, 40]);
    palette
}

fn global_palette(store: &ResourceStore) -> Palette {
    let name = LumpName::parse("PLAYPAL").unwrap();
    let id = store.find(Namespace::Global, name).unwrap();
    store.decode_palette_set(id).unwrap().palettes()[0].clone()
}

fn decode_png(bytes: &[u8]) -> IndexedImage {
    let mut store = ResourceStore::new();
    let lumps: &[(&str, &[u8])] = &[("PLAYPAL", &playpal()), ("SKY1", bytes)];
    store.mount_wad_bytes("png-picture.wad", wad(lumps)).unwrap();
    let sky = LumpName::parse("SKY1").unwrap();
    let id = store.find(Namespace::Global, sky).unwrap();
    store.decode_picture_with_palette(id, &global_palette(&store)).unwrap()
}

#[test]
fn a_png_with_colors_of_the_palette_is_a_palette_picture() {
    // What nobody sees may have any color.
    let image = decode_png(&png(&[[200, 30, 40, 255], [1, 2, 3, 0]], None));
    assert_eq!((image.width, image.height), (2, 1));
    assert_eq!(image.pixels[0], 5);
    assert_eq!(image.coverage, [255, 0]);
    assert_eq!(image.colors, None);
}

#[test]
fn a_png_with_other_colors_keeps_them_beside_the_closest_of_the_palette() {
    let image =
        decode_png(&png(&[[200, 30, 40, 255], [190, 50, 60, 255]], None));
    assert_eq!(image.pixels, [5, 5]);
    let colors = vec![[200, 30, 40, 255], [190, 50, 60, 255]];
    assert_eq!(image.colors, Some(colors));
}

#[test]
fn a_png_can_bring_offsets() {
    let pixel = [[200, 30, 40, 255]];
    let offsets = |given| {
        let image = decode_png(&png(&pixel, given));
        [image.left_offset, image.top_offset]
    };
    assert_eq!(offsets(None), [0, 0]);
    assert_eq!(offsets(Some([-7, 66])), [-7, 66]);
    // No picture is placed that far away.
    assert_eq!(offsets(Some([1 << 20, 0])), [0, 0]);
}

#[test]
fn a_wall_mixes_patches_of_the_palette_and_of_other_colors() {
    let mut definitions = texture_x_with_size("MIXED", 2, 1);
    // The second patch goes one column further right.
    definitions.truncate(definitions.len() - 10);
    let count = definitions.len() - 2;
    definitions[count..].copy_from_slice(&2_i16.to_le_bytes());
    for (x, patch) in [(0_i16, 0_i16), (1, 1)] {
        for value in [x, 0, patch, 1, 0] {
            definitions.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut names = 2_i32.to_le_bytes().to_vec();
    names.extend_from_slice(b"PATCHA\0\0PATCHB\0\0");
    let classic = picture_with_posts(1, &[(0, 1, 5)]);
    let colorful = png(&[[190, 50, 60, 255]], None);
    let mut store = ResourceStore::new();
    let lumps: &[(&str, &[u8])] = &[
        ("PLAYPAL", &playpal()),
        ("PNAMES", &names),
        ("TEXTURE1", &definitions),
        ("P_START", b""),
        ("PATCHA", &classic),
        ("PATCHB", &colorful),
        ("P_END", b""),
    ];
    store.mount_wad_bytes("mixed.wad", wad(lumps)).unwrap();
    let palette = global_palette(&store);
    let walls =
        store.decode_wall_textures_internal(Some(&palette), None).unwrap();
    let wall = walls.get(LumpName::parse("MIXED").unwrap()).unwrap();
    assert_eq!(wall.pixels, [5, 5]);
    assert_eq!(wall.colors, Some(vec![[0; 4], [190, 50, 60, 255]]));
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
fn columns_can_share_a_post_chain() {
    let mut patch = vec![8, 0, 20, 0, 0, 0, 0, 0];
    for _ in 0..8 {
        patch.extend_from_slice(&40_i32.to_le_bytes());
    }
    patch.extend_from_slice(&[0, 20, 0]);
    patch.extend(1..=20);
    patch.extend_from_slice(&[0, 255]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("shared.wad", wad(&[("PATCHA", &patch)])).unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("PATCHA").unwrap())
        .unwrap();
    let image = store.decode_picture(id).unwrap();
    for row in 0..20 {
        for column in 0..8 {
            assert_eq!(
                image.pixels[row * 8 + column],
                u8::try_from(row + 1).unwrap()
            );
            assert_eq!(image.coverage[row * 8 + column], 255);
        }
    }
}

#[test]
fn a_high_resolution_picture_stands_for_those_mounted_before_it() {
    let classic = picture_with_posts(1, &[(0, 1, 5)]);
    let detailed = png(&[[200, 30, 40, 255], [190, 50, 60, 255]], None);
    let mut names = 1_i32.to_le_bytes().to_vec();
    names.extend_from_slice(b"PATCH\0\0\0");
    let mut store = ResourceStore::new();
    let base: &[(&str, &[u8])] = &[
        ("PLAYPAL", &playpal()),
        ("PNAMES", &names),
        ("TEXTURE1", &texture_x_with_size("WALL", 1, 1)),
        ("P_START", b""),
        ("PATCH", &classic),
        ("P_END", b""),
    ];
    let base = store.mount_wad_bytes("base.wad", wad(base)).unwrap();
    let palette = global_palette(&store);
    let name = |name| LumpName::parse(name).unwrap();
    let source = |store: &ResourceStore| {
        store.decode_wall_textures().unwrap().source(name("WALL")).unwrap()
    };
    assert_eq!(source(&store), base);
    assert!(
        store.decode_high_resolution(name("WALL"), base, &palette).is_none()
    );

    let pack: &[(&str, &[u8])] = &[
        ("HI_START", b""),
        ("WALL", &detailed),
        ("BROKEN", b"\x89PNG"),
        ("HI_END", b""),
    ];
    let pack = store.mount_wad_bytes("pack.wad", wad(pack)).unwrap();
    let found = store.decode_high_resolution(name("WALL"), base, &palette);
    assert_eq!(found.unwrap().width, 2);
    let own = store.decode_high_resolution(name("WALL"), pack, &palette);
    assert!(own.is_some());
    let broken = store.decode_high_resolution(name("BROKEN"), base, &palette);
    assert!(broken.is_none());

    // A wall painted anew later on.
    let later: &[(&str, &[u8])] =
        &[("P_START", b""), ("PATCH", &classic), ("P_END", b"")];
    let later = store.mount_wad_bytes("later.wad", wad(later)).unwrap();
    assert_eq!(source(&store), later);
    assert!(
        store.decode_high_resolution(name("WALL"), later, &palette).is_none()
    );
}
