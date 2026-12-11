use super::*;

#[test]
fn clusters_span_the_planes_they_follow() {
    let heights = ClusterHeights::new(
        &[vec![0, 1], vec![2, 3], vec![]],
        &[],
        &[0.0, 128.0, 24.0, 96.0],
    );

    assert_eq!(heights.bounds(0), [0.0, 128.0]);
    assert_eq!(heights.bounds(1), [24.0, 96.0]);
    // A cluster following no plane spans every plane.
    assert_eq!(heights.bounds(2), [0.0, 128.0]);
}

#[test]
fn a_moving_plane_rebounds_only_its_clusters() {
    let mut heights = ClusterHeights::new(
        &[vec![0, 1], vec![2, 3], vec![1, 2], vec![]],
        &[],
        &[0.0, 128.0, 24.0, 96.0],
    );

    // A door ceiling at plane 3 opens past every other plane.
    heights.update(&[0.0, 128.0, 24.0, 200.0]);

    assert_eq!(heights.bounds(0), [0.0, 128.0]);
    assert_eq!(heights.bounds(1), [24.0, 200.0]);
    assert_eq!(heights.bounds(2), [24.0, 128.0]);
    assert_eq!(heights.bounds(3), [0.0, 200.0]);
}

#[test]
fn a_changed_plane_count_rebounds_every_cluster() {
    let mut heights = ClusterHeights::new(&[vec![0, 1]], &[], &[0.0, 128.0]);
    heights.update(&[8.0, 64.0, 0.0, 0.0]);
    assert_eq!(heights.bounds(0), [8.0, 64.0]);
}

#[test]
fn planes_outside_the_table_are_ignored() {
    let heights = ClusterHeights::new(&[vec![0, 7]], &[], &[16.0, 32.0]);
    assert_eq!(heights.bounds(0), [16.0, 16.0]);
}

#[test]
fn a_cluster_reaches_past_its_planes_by_its_reach() {
    // A masked texture hung 127 units below a sector one unit tall.
    let mut heights = ClusterHeights::new(
        &[vec![0, 1], vec![0, 1]],
        &[[-127.0, 0.0]],
        &[127.0, 128.0],
    );
    assert_eq!(heights.bounds(0), [0.0, 128.0]);
    assert_eq!(heights.bounds(1), [127.0, 128.0]);

    heights.update(&[128.0, 128.0]);
    assert_eq!(heights.bounds(0), [1.0, 128.0]);
}
