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
