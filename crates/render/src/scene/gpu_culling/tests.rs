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
    // `Cluster` packs a vec3 and a u32 twice and two u32s, rounded up to
    // 16 bytes. `View` is five vec4 planes and three u32s rounded up to 16
    // bytes, a matrix and a vec4.
    assert_eq!(std::mem::size_of::<GpuCluster>(), 48);
    assert_eq!(std::mem::size_of::<CullingView>(), 176);
    assert_eq!(
        DRAW_BYTES,
        std::mem::size_of::<wgpu::util::DrawIndexedIndirectArgs>() as u64
    );
}
