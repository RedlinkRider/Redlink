use super::atlas::pack;
use super::*;

#[test]
fn gpu_sprite_layout_matches_pipeline_attributes() {
    assert_eq!(std::mem::size_of::<GpuSprite>(), 44);
    assert_eq!(std::mem::offset_of!(GpuSprite, palette_row), 32);
    assert_eq!(std::mem::offset_of!(GpuSprite, shares), 36);
    assert_eq!(std::mem::offset_of!(GpuSprite, scale), 8);
    assert_eq!(std::mem::offset_of!(GpuSprite, rect), 16);
    assert_eq!(std::mem::size_of::<ScreenUniform>(), 16);
}

#[test]
fn screen_shader_is_valid_wgsl() {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(SCREEN_SHADER).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn border_shader_is_valid_wgsl() {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(super::BORDER_SHADER).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(std::mem::size_of::<BorderUniform>(), 48);
}

fn to_pixels(
    uniform: ScreenUniform,
    [x, y]: [f32; 2],
    [width, height]: [f32; 2],
) -> [f32; 2] {
    let device = [
        uniform.origin[0] + x * uniform.scale[0],
        uniform.origin[1] + y * uniform.scale[1],
    ];
    [(device[0] + 1.0) / 2.0 * width, (1.0 - device[1]) / 2.0 * height]
}

#[test]
fn a_wide_frame_uses_the_full_surface_and_expands_logical_width() {
    let uniform = transform(1920, 1080);
    let size = [1920.0, 1080.0];
    let [screen_width, screen_height] = screen_space_size(1920, 1080);
    assert!((screen_width - 426.666_66).abs() < 1e-3);
    assert_eq!(screen_height, 200.0);
    assert_eq!(to_pixels(uniform, [0.0, 0.0], size), [0.0, 0.0]);
    assert_eq!(
        to_pixels(uniform, [screen_width, screen_height], size),
        [1920.0, 1080.0]
    );
    // Virtual pixels are 1.2 times taller than wide.
    assert!(
        (uniform.scale[1] / uniform.scale[0] * 1080.0 / 1920.0 + 1.2).abs()
            < 1e-6
    );
}

#[test]
fn a_tall_frame_uses_the_full_surface_without_letterboxing() {
    let uniform = transform(600, 1000);
    let size = [600.0, 1000.0];
    let [screen_width, screen_height] = screen_space_size(600, 1000);
    assert!((screen_width - 144.0).abs() < 1e-6);
    assert_eq!(screen_height, 200.0);
    assert_eq!(to_pixels(uniform, [0.0, 0.0], size), [0.0, 0.0]);
    assert_eq!(
        to_pixels(uniform, [screen_width, screen_height], size),
        [600.0, 1000.0]
    );
}

#[test]
fn packing_places_images_without_overlap_inside_the_atlas() {
    let sizes = [[600, 10], [500, 40], [30, 40], [8, 8]];
    let (rects, [width, height]) = pack(&sizes, 4096).unwrap();
    assert_eq!(width, 1024);
    for (rect, size) in rects.iter().zip(&sizes) {
        assert_eq!([rect[2], rect[3]], *size);
        assert!(rect[0] + rect[2] <= width && rect[1] + rect[3] <= height);
    }
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let apart = a[0] + a[2] <= b[0]
                || b[0] + b[2] <= a[0]
                || a[1] + a[3] <= b[1]
                || b[1] + b[3] <= a[1];
            assert!(apart, "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn packing_rejects_atlases_beyond_the_device_limit() {
    assert!(pack(&[[2000, 8]], 1024).is_none());
    assert!(pack(&[[1024, 600], [1024, 600]], 1024).is_none());
    assert!(pack(&[], 1024).is_some());
}

#[test]
fn screen_positions_invert_sprite_placement_across_the_full_surface() {
    let uniform = transform(1920, 1080);
    let [screen_width, _screen_height] = screen_space_size(1920, 1080);
    for point in
        [[0.0, 0.0], [screen_width * 0.5, 100.0], [screen_width, 200.0]]
    {
        let ndc = [
            uniform.origin[0] + point[0] * uniform.scale[0],
            uniform.origin[1] + point[1] * uniform.scale[1],
        ];
        let device =
            [(ndc[0] + 1.0) * 1920.0 * 0.5, (1.0 - ndc[1]) * 1080.0 * 0.5];
        let back = screen_position(device, 1920, 1080);
        assert!(
            (back[0] - point[0]).abs() < 1e-3
                && (back[1] - point[1]).abs() < 1e-3
        );
    }
}

#[test]
fn screen_ndc_positions_invert_sprite_placement_across_the_full_surface() {
    let uniform = transform(1920, 1080);
    let [screen_width, _] = screen_space_size(1920, 1080);
    for point in
        [[0.0, 0.0], [screen_width * 0.5, 100.0], [screen_width, 200.0]]
    {
        let ndc = [
            uniform.origin[0] + point[0] * uniform.scale[0],
            uniform.origin[1] + point[1] * uniform.scale[1],
        ];
        let back = screen_ndc_position(ndc, 1920, 1080);
        assert!(
            (back[0] - point[0]).abs() < 1e-3
                && (back[1] - point[1]).abs() < 1e-3
        );
    }
}

#[test]
fn a_part_of_an_image_keeps_within_it() {
    let image = [100, 50, 40, 20];
    let part = |part| part_of(image, [1.0, 1.0], part);
    assert_eq!(part([0, 0, 40, 20]), image);
    assert_eq!(part([5, 3, 10, 4]), [105, 53, 10, 4]);
    // It ends with the image, and nothing is left beyond it.
    assert_eq!(part([30, 15, 40, 20]), [130, 65, 10, 5]);
    assert_eq!(part([90, 0, 10, 20]), [140, 50, 0, 20]);
    // Two texels of a larger picture take one unit.
    let large = part_of(image, [0.5, 0.5], [5, 3, 10, 4]);
    assert_eq!(large, [110, 56, 20, 8]);
}

#[test]
fn page_frame_is_the_centred_4_by_3_area_and_shrinks_on_narrow_screens() {
    assert_eq!(page_frame(640, 480), PixelRect::whole(640, 480));
    assert_eq!(
        page_frame(1920, 1080),
        PixelRect { x: 240, y: 0, width: 1440, height: 1080 }
    );
    assert_eq!(
        page_frame(480, 640),
        PixelRect { x: 0, y: 140, width: 480, height: 360 }
    );
}

#[test]
fn border_flat_texels_are_page_units_from_the_page_corner() {
    assert_eq!(page_texels(640, 480), [2.0, 2.4, 0.0, 0.0]);
    let [unit_width, unit_height, left, top] = page_texels(1920, 1080);
    assert!((unit_width - 4.5).abs() < 1e-4);
    assert!((unit_height - 5.4).abs() < 1e-4);
    assert!((left - 240.0).abs() < 1e-3);
    assert_eq!(top, 0.0);
}
