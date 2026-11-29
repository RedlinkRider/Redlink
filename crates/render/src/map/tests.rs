use super::*;

fn view(scale: f32, line_width: f32) -> MapView {
    MapView {
        center: [10.0, 20.0],
        scale,
        line_width,
        background: [0, 0, 0, 255],
        grid: None,
    }
}

#[test]
fn gpu_line_layout_matches_pipeline_attributes() {
    // start (8) + end (8) + colour (4)
    assert_eq!(std::mem::size_of::<GpuMapLine>(), 20);
    assert_eq!(std::mem::offset_of!(GpuMapLine, color), 16);
    // Offsets must match the WGSL uniform layout.
    assert_eq!(std::mem::offset_of!(MapUniform, frame_size), 32);
    assert_eq!(std::mem::offset_of!(MapUniform, grid_color), 48);
    assert_eq!(std::mem::offset_of!(MapUniform, grid_spacing), 64);
    assert_eq!(std::mem::size_of::<MapUniform>(), 80);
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
        MapLine { start: [0.0, 0.0], end: [1.0, f32::NAN], color: [255; 4] };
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
fn the_grid_is_passed_through_with_normalized_colour() {
    let grid = MapGrid {
        origin: [-8.0, -8.0],
        spacing: 128.0,
        color: [255, 0, 51, 255],
    };
    let view = MapView { grid: Some(grid), ..view(0.01, 0.005) };
    let uniform = map_uniform(&view, wgpu::TextureFormat::Bgra8Unorm, 320, 200);
    assert_eq!(uniform.grid_origin, [-8.0, -8.0]);
    assert_eq!(uniform.grid_spacing, 128.0);
    assert_eq!(uniform.grid_color, [1.0, 0.0, 0.2, 1.0]);
}
