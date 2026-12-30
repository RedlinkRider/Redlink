use super::*;

fn batch(material: usize, first_index: u32, index_count: u32) -> SceneBatch {
    SceneBatch { material, first_index, index_count }
}

#[test]
fn interleaved_materials_become_one_batch_each() {
    let mut indices = vec![0, 1, 2, 10, 11, 12, 3, 4, 5, 13, 14, 15];
    let mut batches =
        vec![batch(0, 0, 3), batch(1, 3, 3), batch(0, 6, 3), batch(1, 9, 3)];
    group_by_material(
        &mut indices,
        &mut batches,
        &mut [],
        &mut [],
        &mut Vec::new(),
    );
    assert_eq!(indices, [0, 1, 2, 3, 4, 5, 10, 11, 12, 13, 14, 15]);
    assert_eq!(batches, [batch(0, 0, 6), batch(1, 6, 6)]);
}

#[test]
fn switch_batches_stay_separate_and_follow_their_surface() {
    let mut indices = vec![0, 1, 2, 10, 11, 12, 3, 4, 5];
    let mut batches = vec![batch(0, 0, 3), batch(0, 3, 3), batch(0, 6, 3)];
    let mut switches = [SceneSwitch { line: 7, batch: 1, toggled_material: 2 }];
    group_by_material(
        &mut indices,
        &mut batches,
        &mut switches,
        &mut [],
        &mut Vec::new(),
    );
    assert_eq!(batches, [batch(0, 0, 6), batch(0, 6, 3)]);
    assert_eq!(switches[0].batch, 1);
    let switch = batches[switches[0].batch];
    let start = switch.first_index as usize;
    assert_eq!(indices[start..start + 3], [10, 11, 12]);
}

#[test]
fn every_index_is_kept() {
    let mut indices: Vec<u32> = (0..30).collect();
    let mut batches: Vec<_> =
        (0..10).map(|i| batch(i % 3, i as u32 * 3, 3)).collect();
    group_by_material(
        &mut indices,
        &mut batches,
        &mut [],
        &mut [],
        &mut Vec::new(),
    );
    let mut sorted = indices.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, (0..30).collect::<Vec<u32>>());
    assert_eq!(batches.len(), 3);
}

fn vertex_at(x: f32, z: f32) -> SceneVertex {
    use crate::mesh::{
        PlaneKind, ScenePlane, SurfaceKind, SurfaceOwner, VertexLight,
        unlimited,
    };
    let plane = ScenePlane { sector: 0, kind: PlaneKind::Floor };
    SceneVertex {
        position: glam::Vec3::new(x, 0.0, z),
        uv: [0.0; 2],
        height: unlimited(plane),
        texture_anchor: None,
        masked: None,
        light: VertexLight {
            sector: 0,
            colormap: None,
            surface: SurfaceKind::Plane,
        },
        owner: SurfaceOwner::Subsector(0),
        scroll: Default::default(),
    }
}

#[test]
fn clusters_split_batches_by_cell_and_bound_their_vertices() {
    let far = CLUSTER_CELL * 5.0;
    let vertices = [
        vertex_at(0.0, 0.0),
        vertex_at(10.0, 0.0),
        vertex_at(0.0, 10.0),
        vertex_at(far, far),
        vertex_at(far + 10.0, far),
        vertex_at(far, far + 20.0),
    ];
    // One batch interleaving the near and far triangles twice, and a
    // second batch with one near triangle.
    let mut indices = vec![3, 4, 5, 0, 1, 2, 5, 4, 3, 2, 1, 0, 0, 2, 1];
    let batches = [batch(0, 0, 12), batch(1, 12, 3)];
    let clusters = cluster_by_cell(&mut indices, &batches, &vertices);

    assert_eq!(indices, [0, 1, 2, 2, 1, 0, 3, 4, 5, 5, 4, 3, 0, 2, 1]);
    let ranges: Vec<_> = clusters
        .iter()
        .map(|cluster| {
            (cluster.batch, cluster.first_index, cluster.index_count)
        })
        .collect();
    assert_eq!(ranges, [(0, 0, 6), (0, 6, 6), (1, 12, 3)]);
    assert_eq!((clusters[0].min, clusters[0].max), ([0.0, 0.0], [10.0, 10.0]));
    assert_eq!(
        (clusters[1].min, clusters[1].max),
        ([far, far], [far + 10.0, far + 20.0]),
    );
}

#[test]
fn cells_differing_in_one_low_bit_have_keys_differing_in_one_bit() {
    let cell = |x: f32, z: f32| cell_key([x * CLUSTER_CELL, z * CLUSTER_CELL]);
    assert_eq!(cell(2.0, 2.0) ^ cell(3.0, 2.0), 1);
    assert_eq!(cell(2.0, 2.0) ^ cell(2.0, 3.0), 2);
    assert_eq!(cell(2.5, 2.5), cell(2.0, 2.0));
    assert!(cell(-1.0, 0.0) < cell(0.0, 0.0));
}

#[test]
fn changing_planes_merge_only_with_the_same_plane() {
    let mut indices: Vec<u32> = (0..12).collect();
    let mut batches: Vec<_> = (0..4).map(|i| batch(0, i * 3, 3)).collect();
    let mut planes = vec![
        ScenePlaneBatch {
            batch: 0,
            plane: ScenePlane::floor(4),
            own_sky: None,
        },
        ScenePlaneBatch {
            batch: 1,
            plane: ScenePlane::floor(5),
            own_sky: None,
        },
        ScenePlaneBatch {
            batch: 3,
            plane: ScenePlane::floor(4),
            own_sky: None,
        },
    ];
    group_by_material(
        &mut indices,
        &mut batches,
        &mut [],
        &mut [],
        &mut planes,
    );
    assert_eq!(batches, [batch(0, 0, 3), batch(0, 3, 6), batch(0, 9, 3)]);
    assert_eq!(indices, [6, 7, 8, 0, 1, 2, 9, 10, 11, 3, 4, 5]);
    assert_eq!(
        planes,
        [
            ScenePlaneBatch {
                batch: 1,
                plane: ScenePlane::floor(4),
                own_sky: None
            },
            ScenePlaneBatch {
                batch: 2,
                plane: ScenePlane::floor(5),
                own_sky: None
            }
        ]
    );
}
