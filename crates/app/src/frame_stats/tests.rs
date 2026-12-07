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
    let mut stats = FrameStats::new(start, Duration::from_secs(5), false);
    let frame = Duration::from_millis(10);
    let size = [640, 400];
    let at = |seconds| start + Duration::from_secs(seconds);
    assert!(stats.record(at(1), frame, size).is_none());
    assert!(stats.record(at(4), frame, size).is_none());
    let summary = stats.record(at(5), frame, size).unwrap();
    assert_eq!(summary.frames, 3);
    assert!((summary.p50 - 10.0).abs() < 1e-9);
    assert_eq!(summary.surface, (size, false));
    // The next interval starts empty.
    assert!(stats.record(at(6), frame, size).is_none());
}

#[test]
fn a_resize_during_an_interval_is_reported() {
    let start = Instant::now();
    let mut stats = FrameStats::new(start, Duration::from_secs(5), false);
    let frame = Duration::from_millis(10);
    let at = |seconds| start + Duration::from_secs(seconds);
    assert!(stats.record(at(1), frame, [640, 400]).is_none());
    let resized = stats.record(at(5), frame, [1280, 800]).unwrap();
    assert_eq!(resized.surface, ([640, 400], true));
    // The next interval starts at the new size.
    let settled = stats.record(at(10), frame, [1280, 800]).unwrap();
    assert_eq!(settled.surface, ([1280, 800], false));
}

#[test]
fn fps_counter_updates_at_a_quarter_second_and_resets_its_window() {
    let mut counter = FpsCounter::default();
    let frame = Duration::from_millis(50);
    assert_eq!(counter.record(frame), None);
    assert_eq!(counter.record(frame), None);
    assert_eq!(counter.record(frame), None);
    assert_eq!(counter.record(Duration::from_millis(100)), Some(16));
    assert_eq!(counter.record(Duration::from_millis(250)), Some(4));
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
        surface: ([1280, 800], false),
    };
    assert_eq!(
        summary.to_string(),
        "300 frames in 5.0 s (60 fps); frame ms: mean 16.60, p50 16.00, \
         p95 20.00, p99 25.50, max 31.25; surface 1280x800"
    );
    let resized = FrameSummary { surface: ([1280, 800], true), ..summary };
    assert!(
        resized
            .to_string()
            .ends_with("surface 1280x800 (resized during interval)")
    );
}

#[test]
fn gpu_reports_list_each_pass_or_unsupported() {
    assert_eq!(gpu_report(None), "GPU timing unsupported by this device");
    let timings = GpuTimings {
        main: PassTime { total_ms: 3.0, frames: 2 },
        visibility: PassTime { total_ms: 0.25, frames: 1 },
        ..GpuTimings::default()
    };
    assert_eq!(
        gpu_report(Some(timings)),
        "GPU ms per timed frame: main 1.500 (n=2) main+IDs - visibility \
         0.250 (n=1) screen -"
    );
}

#[test]
fn startup_phases_report_the_time_since_the_previous_mark() {
    let start = Instant::now();
    let mut phases = StartupPhases::new(start);
    phases.mark("map", start + Duration::from_micros(2_500));
    phases.mark("scene", start + Duration::from_millis(40));
    assert_eq!(phases.to_string(), "startup ms: map 2.5 scene 37.5");
}

#[test]
fn culling_reports_mean_work_per_scene_frame() {
    assert_eq!(
        culling_report(CullingStats::default()),
        "culling: no scene frames"
    );
    let stats = CullingStats {
        frames: 2,
        clusters_tested: 200,
        clusters_drawn: 50,
        draws: 30,
        indices_drawn: 250,
        indices_total: 1000,
        record_time: Duration::from_micros(300),
        gpu_frames: 0,
    };
    assert_eq!(
        culling_report(stats),
        "culling per frame: 25 of 100 clusters, 15 draws, 25.0% of indices, \
         recording 0.150 ms"
    );
}

#[test]
fn gpu_culling_reports_the_work_the_cpu_still_sees() {
    let stats = CullingStats {
        frames: 2,
        clusters_tested: 200,
        draws: 30,
        indices_total: 1000,
        record_time: Duration::from_micros(100),
        gpu_frames: 2,
        ..CullingStats::default()
    };
    assert_eq!(
        culling_report(stats),
        "culling per frame: GPU in 2 of 2 frames, 100 clusters, 15 draws, \
         recording 0.050 ms"
    );
}

#[test]
fn occlusion_reports_visible_and_hidden_shares() {
    assert_eq!(occlusion_report(None), "occlusion probe: no sample");
    let sample = OcclusionSample {
        clusters: 40,
        visible_clusters: 10,
        indices: 1000,
        visible_indices: 300,
    };
    assert_eq!(
        occlusion_report(Some(sample)),
        "occlusion probe: 10 of 40 frustum-visible clusters visible, \
         30.0% of their indices; 70.0% hidden"
    );
}

#[test]
fn headings_are_map_angles_in_degrees() {
    assert_eq!(heading_report(None), "heading -");
    // The world's -Z axis is the map's +Y, so facing it is 90 degrees.
    assert_eq!(heading_report(Some(Vec3::NEG_Z)), "heading 90°");
    assert_eq!(heading_report(Some(Vec3::new(1.0, 0.0, 1.0))), "heading 315°");
}
