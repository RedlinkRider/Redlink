use super::*;

#[test]
fn hierarchical_depth_shader_is_valid_wgsl() {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(SHADER).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn hierarchical_depth_halves_the_depth_target_down_to_one_texel() {
    assert_eq!(hierarchical_extent(1600, 900), ([800, 450], 10));
    assert_eq!(hierarchical_extent(1, 1), ([1, 1], 1));
    assert_eq!(hierarchical_extent(5, 3), ([3, 2], 2));
}
