use super::*;

#[test]
fn percentiles_use_the_nearest_rank() {
    let mut frames: Vec<f64> = (1..=100).rev().map(f64::from).collect();
    let summary = summarize(&mut frames, 2.0).unwrap();
    assert_eq!(summary.frames, 100);
    assert_eq!(
        (summary.p50, summary.p95, summary.p99, summary.max),
        (50.0, 95.0, 99.0, 100.0)
    );
    assert!((summary.mean - 50.5).abs() < 1e-9);
}

#[test]
fn an_empty_interval_has_no_summary() {
    assert_eq!(summarize(&mut [], 1.0), None);
}

#[test]
fn a_summary_is_reported_once_per_interval() {
    let start = Instant::now();
    let mut stats = FrameStats::new(start, Duration::from_secs(5));
    let frame = Duration::from_millis(10);
    assert!(stats.record(start + Duration::from_secs(1), frame).is_none());
    assert!(stats.record(start + Duration::from_secs(4), frame).is_none());
    let summary = stats.record(start + Duration::from_secs(5), frame).unwrap();
    assert_eq!(summary.frames, 3);
    assert!((summary.p50 - 10.0).abs() < 1e-9);
    // The next interval starts empty.
    assert!(stats.record(start + Duration::from_secs(6), frame).is_none());
}

#[test]
fn summaries_print_rates_and_milliseconds() {
    let summary = FrameSummary {
        frames: 300,
        seconds: 5.0,
        mean: 16.6,
        p50: 16.0,
        p95: 20.0,
        p99: 25.5,
        max: 31.25,
    };
    assert_eq!(
        summary.to_string(),
        "300 frames in 5.0 s (60 fps); frame ms: mean 16.60, p50 16.00, \
         p95 20.00, p99 25.50, max 31.25"
    );
}
