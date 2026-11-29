use super::*;
use crate::TextureAnchor;

#[test]
fn gpu_vertex_layout_matches_pipeline_attributes() {
    // position (12) + uv (8) + planes (16) + anchor (8) + surface (4)
    assert_eq!(std::mem::size_of::<GpuVertex>(), 48);
    assert_eq!(std::mem::offset_of!(GpuVertex, surface), 44);
    assert_eq!(std::mem::offset_of!(GpuVertex, uv), 12);
    assert_eq!(std::mem::offset_of!(GpuVertex, planes), 20);
    assert_eq!(std::mem::offset_of!(GpuVertex, anchor), 36);
    assert_eq!(std::mem::size_of::<CameraUniform>(), 64);
}

#[test]
fn scene_shader_is_valid_wgsl() {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(include_str!("../scene.wgsl")).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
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

fn vertex() -> SceneVertex {
    SceneVertex {
        position: [1.0, 2.0, 3.0],
        uv: [0.5, 0.25],
        height_plane: 1,
        height_limit: HeightLimit::AtMost(3),
        texture_anchor: Some(TextureAnchor {
            plane: 2,
            offset: 8.0,
            texture_height: 64.0,
        }),
        surface: Some(9),
    }
}

#[test]
fn vertices_pack_plane_references_and_anchor() {
    let packed = gpu_vertex(&vertex(), 4).unwrap();
    assert_eq!(packed.planes, [1, 3, LIMIT_AT_MOST, 2]);
    assert_eq!(packed.anchor, [8.0, 1.0 / 64.0]);
    assert_eq!(packed.surface, 9);
    let flat = SceneVertex {
        height_limit: HeightLimit::None,
        texture_anchor: None,
        surface: None,
        ..vertex()
    };
    let packed = gpu_vertex(&flat, 4).unwrap();
    assert_eq!(packed.planes, [1, 1, LIMIT_NONE, NO_PLANE]);
    assert_eq!(packed.surface, NO_SURFACE);
}

#[test]
fn vertices_must_reference_existing_planes() {
    for broken in [
        SceneVertex { height_plane: 4, ..vertex() },
        SceneVertex { height_limit: HeightLimit::AtLeast(9), ..vertex() },
        SceneVertex {
            texture_anchor: Some(TextureAnchor {
                plane: NO_PLANE,
                offset: 0.0,
                texture_height: 64.0,
            }),
            ..vertex()
        },
    ] {
        assert!(matches!(
            gpu_vertex(&broken, 4),
            Err(RenderError::InvalidPlaneReference { planes: 4, .. })
        ));
    }
    let zero_height = SceneVertex {
        texture_anchor: Some(TextureAnchor {
            plane: 0,
            offset: 0.0,
            texture_height: 0.0,
        }),
        ..vertex()
    };
    assert!(matches!(
        gpu_vertex(&zero_height, 4),
        Err(RenderError::InvalidPlaneHeight)
    ));
}

#[test]
fn plane_height_updates_must_match_the_uploaded_table() {
    assert!(validate_plane_heights(&[0.0, 128.0], 2).is_ok());
    assert!(matches!(
        validate_plane_heights(&[0.0], 2),
        Err(RenderError::PlaneHeightCount { expected: 2, actual: 1 })
    ));
    assert!(validate_plane_heights(&[], 0).is_err());
    assert!(matches!(
        validate_plane_heights(&[0.0, f32::NAN], 2),
        Err(RenderError::InvalidPlaneHeight)
    ));
}
