//! Pictures with colors of their own, beside the same in palette colors.

use crate::{
    BlendOrder, ColorBlindFilter, HeightLimit, RendererSelection, SceneBatch,
    SceneColormap, SceneMaterial, SceneUpload, SceneVertex, ScreenImage,
    ScreenShade, ScreenSprite, SurfaceKind, SurfaceSize, ViewLight,
    WorldSprite, WorldSpriteImage,
};

type Renderer = crate::Renderer<'static>;

const ROWS: u32 = 33;
/// The palette index and the color that both halves of the wall show.
const INDEX: u8 = 0b1011_0110;
const COLOR: [u8; 4] = [180, 180, 170, 255];

/// Colors of all kinds under 32 rows of darkness and one of inverted grays.
fn lit(change: impl Fn([f32; 3]) -> [f32; 3]) -> Vec<u8> {
    let row = |row: u32| {
        let change = &change;
        (0..=u8::MAX).flat_map(move |index| {
            let color = [
                f32::from(index >> 5) * 36.0,
                f32::from((index >> 2) % 8) * 36.0,
                f32::from(index % 4) * 85.0,
            ];
            let [red, green, blue] = change(if row < 32 {
                color.map(|it| it * (32 - row) as f32 / 32.0)
            } else {
                [255.0 - color.iter().sum::<f32>() / 3.0; 3]
            })
            .map(|it| it.round() as u8);
            [red, green, blue, 255]
        })
    };
    (0..ROWS).flat_map(row).collect()
}

/// The texels of a picture whose left half has palette colors and whose right
/// half has colors of its own over another index.
const TEXELS: [u8; 4] = [INDEX, 255, 3, 255];
const COLORS: [[u8; 4]; 2] = [[0; 4], COLOR];

/// A wall that shows them, or only their palette colors.
fn upload_wall(renderer: &mut Renderer, colors: Option<&[[u8; 4]]>) {
    let vertices = [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]].map(
        |[x, up]: [f32; 2]| SceneVertex {
            position: [256.0 * x, 0.0, -64.0],
            uv: [0.5 + 0.5 * x, 0.5],
            height_plane: up as u32,
            height_limit: HeightLimit::None,
            texture_anchor: None,
            masked: None,
            light_sector: 0,
            colormap: None,
            surface: SurfaceKind::Wall,
            surface_id: None,
            scroll: crate::mesh::TextureScroll::default(),
        },
    );
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &[0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
            materials: &[SceneMaterial {
                width: 2,
                height: 1,
                texels: &TEXELS,
                colors,
                drawn_size: None,
                sky_projection: Default::default(),
                cut_out: false,
                translucency: None,
            }],
            batches: &[SceneBatch {
                material: 0,
                first_index: 0,
                index_count: 12,
            }],
            clusters: &[],
            blend_order: &BlendOrder::default(),
            plane_heights: &[-64.0, 128.0],
            sector_lights: &[255],
            scroll_count: 0,
            colormap: SceneColormap { rows: ROWS, pixels: &lit(|it| it) },
        })
        .unwrap();
}

/// The colors of the left and the right half under a colormap row.
fn halves(renderer: &mut Renderer, row: u32) -> [[u8; 4]; 2] {
    renderer.set_view_light(ViewLight {
        fixed_colormap: Some(row),
        ..ViewLight::default()
    });
    renderer.set_camera([0.0, 32.0, 0.0], [0.0, 0.0, -1.0], 0).unwrap();
    seen(renderer)
}

fn seen(renderer: &mut Renderer) -> [[u8; 4]; 2] {
    let shot = renderer.screenshot().unwrap();
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    let middle = (shot.height / 2 * shot.width) as usize;
    let quarter = shot.width as usize / 4;
    [pixels[middle + quarter], pixels[middle + 3 * quarter]]
}

/// Places a sprite with the same halves in front of the wall.
fn place_sprite(renderer: &mut Renderer) {
    // Two texels, drawn as large as any sprite.
    let image = WorldSpriteImage {
        width: 2,
        height: 1,
        offset: [32, 32],
        texels: &TEXELS,
        colors: Some(&COLORS),
        drawn_size: Some([64, 32]),
    };
    // One without true colors beside it.
    let plain = WorldSpriteImage {
        width: 200,
        texels: &[0, 255].repeat(200),
        colors: None,
        ..image
    };
    renderer
        .set_world_sprite_images(&[plain, image], &lit(|it| it), ROWS)
        .unwrap();
    let sprite = WorldSprite {
        image: 1,
        position: [0.0, 16.0, -20.0],
        floor_height: 0.0,
        light_level: 255,
        colormap: 0,
        fuzz: false,
        translucency: None,
    };
    renderer.set_world_sprites(&[sprite]).unwrap();
}

fn renderer() -> Option<Renderer> {
    let size = SurfaceSize::new(64, 48);
    Renderer::new_headless(size, RendererSelection::Auto)
        .inspect_err(|error| {
            eprintln!("SKIPPED: no headless renderer: {error}");
        })
        .ok()
}

#[test]
fn light_changes_true_colors_as_it_changes_the_palette() {
    check(|renderer| upload_wall(renderer, Some(&COLORS)));
}

#[test]
fn light_changes_true_color_sprites_too() {
    check(|renderer| {
        upload_wall(renderer, None);
        place_sprite(renderer);
    });
}

fn check(upload: impl Fn(&mut Renderer)) {
    let Some(mut renderer) = renderer() else { return };
    renderer.set_screen_blocks(12);
    let alike = |renderer: &mut Renderer, what: &str| {
        for row in 0..ROWS {
            let [palette, own] = halves(renderer, row);
            for (a, b) in palette.iter().zip(own) {
                assert!(
                    a.abs_diff(b) <= 2,
                    "{what} {row}: {palette:?} {own:?}"
                );
            }
        }
    };
    upload(&mut renderer);
    assert_eq!(halves(&mut renderer, 0), [COLOR; 2]);
    alike(&mut renderer, "plain");

    // The red view of a hurt player, and back.
    let red =
        lit(|[red, green, blue]| [red / 2.0 + 127.0, green / 2.0, blue / 2.0]);
    let plain = lit(|it| it);
    renderer.set_palette(&red[..1024], &red).unwrap();
    alike(&mut renderer, "red");
    renderer.set_palette(&plain[..1024], &plain).unwrap();
    assert_eq!(halves(&mut renderer, 0), [COLOR; 2]);

    renderer.set_gamma(3);
    renderer.set_palette(&plain[..1024], &plain).unwrap();
    alike(&mut renderer, "gamma");
    // A scene uploaded with gamma correction looks the same.
    let before = halves(&mut renderer, 5);
    upload(&mut renderer);
    assert_eq!(halves(&mut renderer, 5), before);

    // The filter works in linear light, so the fit is less close.
    renderer.set_gamma(0);
    renderer.set_color_blind_filter(ColorBlindFilter::Deuteranopia);
    renderer.set_palette(&plain[..1024], &plain).unwrap();
    let [palette, own] = halves(&mut renderer, 0);
    for (a, b) in palette.iter().zip(own) {
        assert!(a.abs_diff(b) <= 24, "{palette:?} {own:?}");
    }
}

#[test]
fn screen_pictures_show_true_colors() {
    let Some(mut renderer) = renderer() else { return };
    upload_wall(&mut renderer, None);
    renderer.set_screen_blocks(12);
    renderer.set_camera([0.0, 32.0, 0.0], [0.0, 0.0, -1.0], 0).unwrap();
    // Dark red letters of the menu font, which turn into gold.
    const RED: u8 = 180;
    let image = |texels, colors| ScreenImage {
        width: 2,
        height: 1,
        texels,
        colors: Some(colors),
        drawn_size: Some([20, 10]),
    };
    let lit = lit(|it| it);
    let palette = [&lit[..1024], &lit].concat();
    let images = [
        image(&TEXELS, &COLORS),
        image(&[RED, 255, RED, 255], &[[0; 4], [150, 30, 20, 255]]),
    ];
    renderer.set_screen_images(&images, &palette).unwrap();
    let mut show = |image, shade| {
        let sprite = ScreenSprite {
            image,
            position: [0.0; 2],
            scale: [13.4, 20.0],
            shade,
            framed: false,
            part: None,
        };
        renderer.set_screen_sprites(&[sprite]).unwrap();
        seen(&mut renderer)
    };
    assert_eq!(show(0, ScreenShade::Plain), [COLOR; 2]);
    // The palette half is one of the reds of the font.
    assert_eq!(show(0, ScreenShade::GoldTranslation)[1], COLOR);
    for row in 0..ROWS {
        let [palette, own] = show(0, ScreenShade::Colormap(row));
        for (a, b) in palette.iter().zip(own) {
            assert!(a.abs_diff(b) <= 2, "{row}: {palette:?} {own:?}");
        }
    }
    assert_eq!(show(1, ScreenShade::Plain)[1], [150, 30, 20, 255]);
    let [gold, own] = show(1, ScreenShade::GoldTranslation);
    assert_eq!(gold, own);
    // The right half alone fills the screen.
    let half = ScreenSprite {
        image: 1,
        position: [0.0; 2],
        scale: [26.8, 20.0],
        shade: ScreenShade::Plain,
        framed: false,
        part: Some([10, 0, 10, 10]),
    };
    renderer.set_screen_sprites(&[half]).unwrap();
    assert_eq!(seen(&mut renderer), [[150, 30, 20, 255]; 2]);
    // Beyond the picture there is only the wall, whose right half is blue.
    let none = ScreenSprite { part: Some([20, 0, 10, 10]), ..half };
    renderer.set_screen_sprites(&[none]).unwrap();
    assert_eq!(seen(&mut renderer), [COLOR, [0, 0, 255, 255]]);

    // Around a smaller view, tiled.
    renderer.set_screen_sprites(&[]).unwrap();
    renderer.set_screen_border_fill(Some(0)).unwrap();
    renderer.set_screen_blocks(3);
    renderer.set_camera([0.0, 32.0, 0.0], [0.0, 0.0, -1.0], 0).unwrap();
    let shot = renderer.screenshot().unwrap();
    assert_eq!(shot.rgba[..4 * 16], COLOR.repeat(16));
}

#[test]
fn the_view_ends_where_the_status_bar_begins() {
    let Some(mut renderer) = renderer() else { return };
    upload_wall(&mut renderer, None);
    let lit = lit(|it| it);
    let palette = [&lit[..1024], &lit].concat();
    let border = ScreenImage {
        width: 1,
        height: 1,
        texels: &[3, 255],
        colors: None,
        drawn_size: None,
    };
    renderer.set_screen_images(&[border], &palette).unwrap();
    renderer.set_screen_border_fill(Some(0)).unwrap();
    // The first row that does not show the wall left of the middle.
    let mut end = |blocks, bar| {
        renderer.set_screen_blocks(blocks);
        renderer.set_status_bar_height(bar);
        renderer.set_camera([0.0, 32.0, 0.0], [0.0, 0.0, -1.0], 0).unwrap();
        let shot = renderer.screenshot().unwrap();
        let (rows, _) = shot.rgba.as_chunks::<{ 4 * 64 }>();
        let is_wall = |row: &&[u8; 4 * 64]| row[4 * 16..4 * 17] == COLOR;
        rows.iter().skip(12).take_while(is_wall).count() + 12
    };
    // The screen is 48 high here, so 25 of its 200 rows are 6 pixels.
    assert_eq!(end(10, Some(50)), 36);
    assert_eq!(end(11, Some(50)), 36);
    assert_eq!(end(10, Some(0)), 48);
    assert_eq!(end(12, None), 48);
}
