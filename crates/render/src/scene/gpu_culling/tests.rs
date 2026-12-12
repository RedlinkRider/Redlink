use super::*;

#[test]
fn culling_shader_is_valid_wgsl() {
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
fn shader_structs_match_their_rust_layouts() {
    assert_eq!(std::mem::size_of::<GpuCluster>(), 48);
    assert_eq!(
        DRAW_BYTES,
        std::mem::size_of::<wgpu::util::DrawIndexedIndirectArgs>() as u64
    );
}
