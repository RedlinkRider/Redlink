use super::*;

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
fn startup_phases_report_the_time_since_the_previous_mark() {
    let start = Instant::now();
    let mut phases = StartupPhases::new(start);
    phases.mark("map", start + Duration::from_micros(2_500));
    phases.mark("scene", start + Duration::from_millis(40));
    assert_eq!(phases.to_string(), "startup ms: map 2.5 scene 37.5");
}
