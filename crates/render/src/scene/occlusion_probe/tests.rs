use super::*;

#[test]
fn clusters_with_any_passing_sample_count_as_visible() {
    let ranges = [0..6, 6..9, 9..21];
    let samples = [0, 1, 40];

    assert_eq!(
        summarize(&ranges, &samples),
        OcclusionSample {
            clusters: 3,
            visible_clusters: 2,
            indices: 21,
            visible_indices: 15,
        }
    );
}

#[test]
fn an_empty_probe_reports_nothing() {
    assert_eq!(summarize(&[], &[]), OcclusionSample::default());
}
