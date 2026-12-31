use super::*;

fn view(scale: f32, line_width: f32) -> MapView {
    MapView {
        center: [10.0, 20.0],
        scale,
        line_width,
        background_index: 0,
        grid: None,
    }
}

#[test]
fn gpu_line_layout_matches_pipeline_attributes() {
    // start (8) + end (8) + colour (4)
    assert_eq!(std::mem::size_of::<GpuMapLine>(), 20);
    assert_eq!(std::mem::offset_of!(GpuMapLine, palette_index), 16);
    // Offsets must match the WGSL uniform layout.
    assert_eq!(std::mem::offset_of!(MapUniform, frame_size), 32);
    assert_eq!(std::mem::offset_of!(MapUniform, grid_index), 48);
    assert_eq!(std::mem::offset_of!(MapUniform, grid_spacing), 52);
    assert_eq!(std::mem::size_of::<MapUniform>(), 64);
}

#[test]
fn map_shader_is_valid_wgsl() {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(include_str!("../map.wgsl")).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn non_finite_lines_are_rejected() {
    let line =
        MapLine { start: [0.0, 0.0], end: [1.0, f32::NAN], palette_index: 255 };
    assert!(matches!(gpu_lines(&[line]), Err(RenderError::InvalidMapLine)));
    let line = MapLine { end: [1.0, 1.0], ..line };
    assert_eq!(gpu_lines(&[line]).unwrap()[0].end, [1.0, 1.0]);
}

#[test]
fn the_view_spans_frame_heights_independently_of_resolution() {
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let small = map_uniform(&view(0.01, 0.005), format, 640, 400);
    let large = map_uniform(&view(0.01, 0.005), format, 2560, 1600);
    assert_eq!(
        (small.scale, small.half_width),
        (large.scale, large.half_width)
    );
    assert_eq!(large.frame_size, [2560.0, 1600.0]);
    // Vertically, one frame height is two device units.
    assert_eq!(small.scale[1], 0.02);
    assert_eq!(small.scale[0], 0.02 / 1.6);
    assert_eq!(small.half_width, [0.005 / 1.6, 0.005]);
    assert_eq!(small.center, [10.0, 20.0]);
}

#[test]
fn lines_are_never_thinner_than_one_pixel() {
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let uniform = map_uniform(&view(0.01, 0.0), format, 200, 100);
    assert_eq!(uniform.half_width, [0.005, 0.01]);
}

#[test]
fn colours_are_linearized_only_for_srgb_targets() {
    let srgb = wgpu::TextureFormat::Bgra8UnormSrgb;
    let plain = wgpu::TextureFormat::Bgra8Unorm;
    assert_eq!(map_uniform(&view(1.0, 0.0), srgb, 1, 1).linear_output, 1);
    assert_eq!(map_uniform(&view(1.0, 0.0), plain, 1, 1).linear_output, 0);
    let grey = [128, 128, 128, 255];
    assert!((clear_color(grey, plain).r - 128.0 / 255.0).abs() < 1e-9);
    assert!((clear_color(grey, srgb).r - 0.2158605).abs() < 1e-6);
    assert_eq!(clear_color(grey, srgb).a, 1.0);
}

#[test]
fn the_grid_is_passed_through_with_its_palette_index() {
    let grid =
        MapGrid { origin: [-8.0, -8.0], spacing: 128.0, palette_index: 104 };
    let view = MapView { grid: Some(grid), ..view(0.01, 0.005) };
    let uniform = map_uniform(&view, wgpu::TextureFormat::Bgra8Unorm, 320, 200);
    assert_eq!(uniform.grid_origin, [-8.0, -8.0]);
    assert_eq!(uniform.grid_spacing, 128.0);
    assert_eq!(uniform.grid_index, 104);
}

#[cfg(not(target_arch = "wasm32"))]
fn headless(width: u32, height: u32) -> Option<crate::Renderer<'static>> {
    let size = SurfaceSize::new(width, height);
    match crate::Renderer::new_headless(size, crate::RendererSelection::Auto) {
        Ok(renderer) => Some(renderer),
        Err(RenderError::RequestAdapter(_) | RenderError::RequestDevice(_)) => {
            eprintln!("SKIPPED: no GPU adapter or device is available");
            None
        }
        Err(error) => panic!("{error}"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn palette_changes_recolour_the_existing_map_at_both_aspects() {
    let Some(mut renderer) = headless(120, 90) else { return };
    for (set, y, palette_index) in
        [(MapLineSet::Level, 20.0, 176), (MapLineSet::Markers, -20.0, 209)]
    {
        let line = MapLine { start: [-15.0, y], end: [15.0, y], palette_index };
        renderer.set_map_lines(set, &[line]).unwrap();
    }
    renderer
        .set_map_view(Some(MapView {
            center: [0.0; 2],
            grid: Some(MapGrid {
                origin: [0.0; 2],
                spacing: 128.0,
                palette_index: 104,
            }),
            ..view(0.01, 0.04)
        }))
        .unwrap();

    for width in [120, 160] {
        renderer.resize(SurfaceSize::new(width, 90));
        for red in [0, 255] {
            let palette: [[u8; 4]; 256] =
                std::array::from_fn(|i| [red, i as u8, 64, 255]);
            renderer.set_palette(bytemuck::cast_slice(&palette), &[]).unwrap();
            let shot = renderer.screenshot().unwrap();
            for (x, y, index) in [
                (width - 1, 0, 0),
                (width / 2, 45, 104),
                (width / 2 + 5, 27, 176),
                (width / 2 + 5, 63, 209),
            ] {
                let offset = ((y * width + x) * 4) as usize;
                assert_eq!(&shot.rgba[offset..offset + 4], &palette[index]);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_small_map_lies_between_the_pictures_around_it() {
    use crate::{ScreenImage, ScreenShade, ScreenSprite};

    // At this size, a pixel is one unit of the screen high and 1.2 wide.
    let Some(mut renderer) = headless(240, 200) else { return };
    let palette: Vec<u8> =
        (0..=255).flat_map(|index| [index, 255 - index, 64, 255]).collect();
    let texels = [[200, 255], [100, 255]];
    let images = texels.each_ref().map(|texels| ScreenImage {
        width: 1,
        height: 1,
        texels,
        colors: None,
        drawn_size: None,
    });
    renderer.set_screen_images(&images, &palette).unwrap();
    renderer.set_palette(&palette, &[]).unwrap();
    let line = |start, end| MapLine { start, end, palette_index: 7 };
    let lines = [
        line([-40.0, 0.0], [40.0, 0.0]),
        // Far beyond the edges of the small map.
        line([0.0, -900.0], [0.0, 900.0]),
    ];
    renderer.set_map_lines(MapLineSet::Level, &lines).unwrap();
    let sprite = |image, position, scale| ScreenSprite {
        image,
        position,
        scale,
        shade: ScreenShade::Plain,
        framed: false,
        part: None,
    };
    let small = ScreenSprite {
        shade: ScreenShade::SmallMap,
        ..sprite(99, [120.0, 100.0], [96.0, 40.0])
    };
    let sprites = [
        sprite(0, [0.0; 2], [288.0, 200.0]),
        small,
        sprite(1, [180.0, 90.0], [48.0, 60.0]),
    ];
    renderer.set_screen_sprites(&sprites).unwrap();
    let mut shot = |darkness| {
        let map = SmallMap {
            center: [0.0; 2],
            units_across: 160.0,
            line_width: 0.02,
            darkness,
        };
        renderer.set_small_map(Some(map)).unwrap();
        let shot = renderer.screenshot().unwrap();
        move |x: usize, y: usize| {
            let at = (y * 240 + x) * 4;
            [shot.rgba[at], shot.rgba[at + 1], shot.rgba[at + 2]]
        }
    };
    let [behind, front, lines] = [[200, 55, 64], [100, 155, 64], [7, 248, 64]];
    let black = shot(1.0);
    assert_eq!(black(105, 120), [0; 3]);
    assert_eq!(black(125, 120), lines);
    assert_eq!(black(140, 101), lines);
    assert_eq!(black(140, 98), behind);
    assert_eq!(black(140, 142), behind);
    assert_eq!(black(155, 120), front);
    let clear = shot(0.0);
    assert_eq!(clear(105, 120), behind);
    assert_eq!(clear(125, 120), lines);
    let dark = shot(0.5)(105, 120);
    assert!(dark[0] > 0 && dark[0] < behind[0], "{dark:?}");
}
