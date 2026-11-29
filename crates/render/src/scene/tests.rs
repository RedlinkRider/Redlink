use super::*;

#[test]
fn gpu_vertex_layout_is_three_f32_values() {
    assert_eq!(std::mem::size_of::<GpuVertex>(), 12);
    assert_eq!(std::mem::size_of::<CameraUniform>(), 64);
}
