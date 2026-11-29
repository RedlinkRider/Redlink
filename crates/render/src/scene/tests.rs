use super::*;

#[test]
fn gpu_vertex_layout_contains_position_and_uv() {
    assert_eq!(std::mem::size_of::<GpuVertex>(), 20);
    assert_eq!(std::mem::size_of::<CameraUniform>(), 64);
}

#[test]
fn material_batches_must_reference_valid_ranges_and_materials() {
    let valid = [SceneBatch { material: 0, first_index: 0, index_count: 6 }];
    assert!(validate_batches(6, 1, &valid).is_ok());
    assert!(
        validate_batches(
            6,
            1,
            &[SceneBatch { material: 1, first_index: 0, index_count: 6 }]
        )
        .is_err()
    );
    assert!(
        validate_batches(
            6,
            1,
            &[SceneBatch { material: 0, first_index: 3, index_count: 6 }]
        )
        .is_err()
    );
}
