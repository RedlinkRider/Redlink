use super::StatsCount;

const TIC: f32 = 1.0 / 35.0 + 1e-6;

fn run_tics(count: &mut StatsCount, tics: u32) {
    for _ in 0..tics {
        count.advance(TIC);
    }
}

#[test]
fn tallies_count_up_two_percent_a_tic_after_a_second_each() {
    let mut count = StatsCount::new([5, 100, 0], 100, Some(90));
    run_tics(&mut count, 34);
    assert_eq!(count.percent(0), None);
    run_tics(&mut count, 1);
    run_tics(&mut count, 1);
    assert_eq!(count.percent(0), Some(1));
    run_tics(&mut count, 2);
    assert_eq!(count.percent(0), Some(5));
    assert_eq!(count.percent(1), None);
    run_tics(&mut count, 35 + 50);
    assert_eq!(count.percent(1), Some(99));
    run_tics(&mut count, 1);
    assert_eq!(count.percent(1), Some(100));
    run_tics(&mut count, 35 + 1);
    assert_eq!(count.percent(2), Some(0));
    assert_eq!(count.seconds(), None);
    run_tics(&mut count, 35 + 1);
    assert_eq!(
        (count.seconds(), count.par_seconds()),
        (Some(2), Some(Some(2)))
    );
    run_tics(&mut count, 33);
    assert_eq!(
        (count.seconds(), count.par_seconds()),
        (Some(100), Some(Some(90)))
    );
    assert!(!count.done());
    run_tics(&mut count, 34);
    assert!(!count.done());
    run_tics(&mut count, 1);
    assert!(count.done());
}

#[test]
fn a_press_shows_every_tally_at_once() {
    let mut count = StatsCount::new([40, 60, 80], 75, None);
    run_tics(&mut count, 40);
    count.finish();
    assert!(count.done());
    assert_eq!(
        [0, 1, 2].map(|index| count.percent(index)),
        [Some(40), Some(60), Some(80)]
    );
    assert_eq!((count.seconds(), count.par_seconds()), (Some(75), None));
}
