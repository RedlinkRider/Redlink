use super::*;
use glam::camera::rh;

fn batch(first_index: u32, index_count: u32) -> SceneBatch {
    SceneBatch { material: 0, first_index, index_count }
}

fn cluster(batch: usize, first_index: u32, x: f32) -> SceneCluster {
    SceneCluster {
        batch,
        first_index,
        index_count: 3,
        min: [x, -10.0],
        max: [x + 10.0, 10.0],
    }
}

/// Eye at the origin looking along +X, as the scene camera builds it.
fn looking_along_x() -> Mat4 {
    let projection =
        rh::proj::directx::perspective(75f32.to_radians(), 1.6, 1.0, 32_768.0);
    projection * rh::view::look_to_mat4(Vec3::ZERO, Vec3::X, Vec3::Y)
}

fn drawn(culling: &SceneCulling, batches: &[SceneBatch]) -> Vec<Range<u32>> {
    let mut ranges = Vec::new();
    for (index, batch) in batches.iter().enumerate() {
        culling.visible_ranges(
            index,
            batch,
            &mut CullingStats::default(),
            |range| ranges.push(range),
        );
    }
    ranges
}

#[test]
fn frustum_keeps_boxes_ahead_and_rejects_boxes_behind() {
    let frustum = Frustum::from_view_projection(looking_along_x());
    assert!(
        frustum
            .may_see(Vec3::new(100.0, 0.0, -5.0), Vec3::new(110.0, 1.0, 5.0))
    );
    assert!(
        !frustum
            .may_see(Vec3::new(-110.0, 0.0, -5.0), Vec3::new(-100.0, 1.0, 5.0))
    );
    // Far to the side of a narrow view, and straddling the eye.
    assert!(
        !frustum
            .may_see(Vec3::new(10.0, 0.0, 500.0), Vec3::new(20.0, 1.0, 510.0))
    );
    assert!(
        frustum.may_see(Vec3::new(-5.0, -5.0, -5.0), Vec3::new(5.0, 5.0, 5.0))
    );
}

#[test]
fn visible_neighbouring_clusters_merge_and_hidden_ones_are_skipped() {
    // Batch 0: ahead, behind, ahead, ahead. Batch 1 has no clusters.
    let batches = [batch(0, 12), batch(12, 6)];
    let clusters = [
        cluster(0, 0, 100.0),
        cluster(0, 3, -200.0),
        cluster(0, 6, 300.0),
        cluster(0, 9, 400.0),
    ];
    let mut culling =
        SceneCulling::new(&batches, &clusters, &[0.0, 128.0], &[], &[])
            .unwrap();
    assert_eq!(drawn(&culling, &batches), [0..12, 12..18]);
    culling.set_view_projection(looking_along_x());
    assert_eq!(drawn(&culling, &batches), [0..3, 6..12, 12..18]);
}

#[test]
fn stats_count_tested_and_drawn_clusters_draws_and_indices() {
    let batches = [batch(0, 12), batch(12, 6)];
    let clusters = [
        cluster(0, 0, 100.0),
        cluster(0, 3, -200.0),
        cluster(0, 6, 300.0),
        cluster(0, 9, 400.0),
    ];
    let mut culling =
        SceneCulling::new(&batches, &clusters, &[0.0, 128.0], &[], &[])
            .unwrap();
    culling.set_view_projection(looking_along_x());
    let mut stats = CullingStats::default();
    for (index, batch) in batches.iter().enumerate() {
        culling.visible_ranges(index, batch, &mut stats, |_| {});
    }

    assert_eq!(
        stats,
        CullingStats {
            clusters_tested: 4,
            clusters_drawn: 3,
            draws: 3,
            indices_drawn: 15,
            indices_total: 18,
            ..CullingStats::default()
        }
    );
}

#[test]
fn frustum_visible_clusters_are_listed_unmerged() {
    let batches = [batch(0, 12)];
    let clusters = [
        cluster(0, 0, 100.0),
        cluster(0, 3, -200.0),
        cluster(0, 6, 300.0),
        cluster(0, 9, 400.0),
    ];
    let mut culling =
        SceneCulling::new(&batches, &clusters, &[0.0, 128.0], &[], &[])
            .unwrap();
    let mut ranges = vec![0..1, 1..2];
    culling.frustum_visible_clusters(&mut ranges);
    assert_eq!(ranges, [0..3, 3..6, 6..9, 9..12]);

    culling.set_view_projection(looking_along_x());
    culling.frustum_visible_clusters(&mut ranges);
    assert_eq!(ranges, [0..3, 6..9, 9..12]);
}

#[test]
fn each_cluster_is_bounded_by_its_own_planes() {
    // Both clusters lie 100 units ahead; the view's top edge passes about
    // 77 units above the eye there.
    let batches = [batch(0, 6)];
    let clusters = [cluster(0, 0, 100.0), cluster(0, 3, 100.0)];
    let heights = [0.0, 64.0, 500.0, 600.0];
    let mut culling = SceneCulling::new(
        &batches,
        &clusters,
        &heights,
        &[vec![0, 1], vec![2, 3]],
        &[],
    )
    .unwrap();
    culling.set_view_projection(looking_along_x());
    assert_eq!(drawn(&culling, &batches), vec![0..3]);

    // Lowering the high cluster's floor brings it into view.
    culling.set_plane_heights(&[0.0, 64.0, 40.0, 600.0]);
    assert_eq!(drawn(&culling, &batches), vec![0..6]);
}

#[test]
fn clusters_must_tile_their_batch_in_order() {
    let batches = [batch(0, 6), batch(6, 3)];
    let heights = [0.0, 1.0];
    let tiled = [cluster(0, 0, 0.0), cluster(0, 3, 0.0), cluster(1, 6, 0.0)];
    assert!(SceneCulling::new(&batches, &tiled, &heights, &[], &[]).is_ok());
    for clusters in [
        // A gap, an overlap, a batch left partly uncovered, and batches
        // out of order.
        vec![cluster(0, 3, 0.0)],
        vec![cluster(0, 0, 0.0), cluster(0, 0, 0.0)],
        vec![cluster(0, 0, 0.0)],
        vec![cluster(1, 6, 0.0), cluster(0, 0, 0.0), cluster(0, 3, 0.0)],
        vec![cluster(2, 0, 0.0)],
    ] {
        assert!(
            SceneCulling::new(&batches, &clusters, &heights, &[], &[]).is_err()
        );
    }
}
