use super::*;

const TICKS: [u64; 6] = [100, 1_100, 2_000, 2_500, 3_000, 3_250];

#[test]
fn ticks_become_milliseconds_per_pass_that_ran() {
    let mut totals = GpuTimings::default();
    let passes =
        FramePasses { wrote_ids: false, visibility: false, screen: true };
    // 1000 ticks at 1000 ns per tick is one millisecond.
    add_frame(&mut totals, &TICKS, 1000.0, passes);
    assert_eq!(totals.main, PassTime { total_ms: 1.0, frames: 1 });
    assert_eq!(totals.screen, PassTime { total_ms: 0.25, frames: 1 });
    assert_eq!(totals.visibility, PassTime::default());
    assert_eq!(totals.main_with_ids, PassTime::default());
}

#[test]
fn frames_writing_surface_ids_are_timed_separately() {
    let mut totals = GpuTimings::default();
    let passes =
        FramePasses { wrote_ids: true, visibility: true, screen: false };
    add_frame(&mut totals, &TICKS, 1000.0, passes);
    add_frame(&mut totals, &TICKS, 1000.0, passes);
    assert_eq!(totals.main_with_ids.mean_ms(), Some(1.0));
    assert_eq!(totals.visibility.mean_ms(), Some(0.5));
    assert_eq!(totals.main.mean_ms(), None);
}

#[test]
fn backwards_or_missing_timestamps_are_skipped() {
    let mut totals = GpuTimings::default();
    let all = FramePasses { wrote_ids: false, visibility: true, screen: true };
    add_frame(&mut totals, &[500, 100, 0, 0], 1.0, all);
    assert_eq!(totals.main.frames, 0);
    assert_eq!(totals.visibility.frames, 1);
    assert_eq!(totals.screen.frames, 0);
}
