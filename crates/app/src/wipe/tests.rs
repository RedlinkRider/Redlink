use super::*;

#[test]
fn a_four_by_three_surface_melts_in_160_columns_starting_together_or_late() {
    let mut random = fastrand::Rng::with_seed(7);
    let melt = Melt::new((640, 480), &mut random);
    assert_eq!(melt.columns.len(), 160);
    assert!(
        melt.columns.iter().all(|&column| (LATEST_START..=0).contains(&column))
    );
    assert!(melt.columns.windows(2).all(
        |pair| matches!(pair, [left, right] if (left - right).abs() <= 1)
    ));
    assert!(melt.distances().iter().all(|&distance| distance == 0.0));
}

#[test]
fn a_column_accelerates_then_falls_eight_rows_a_tic() {
    let falls: Vec<i32> =
        std::iter::successors(Some(-2), |&column| Some(fall(column)))
            .take(8)
            .collect();
    assert_eq!(falls, [-2, -1, 0, 1, 3, 7, 15, 31]);
    assert_eq!(fall(31), 39);
    assert_eq!(fall(196), SCREEN_ROWS);
    assert_eq!(fall(SCREEN_ROWS), SCREEN_ROWS);
}

#[test]
fn the_melt_finishes_within_its_longest_column() {
    let mut random = fastrand::Rng::with_seed(1);
    let mut melt = Melt::new((320, 240), &mut random);
    assert!(!melt.advance(TIC_SECONDS * 0.5));
    let mut tics = 0;
    while !melt.advance(TIC_SECONDS) {
        tics += 1;
        assert!(tics < 15 + 5 + 23, "the melt must end");
    }
    assert!(melt.distances().iter().all(|&distance| distance == 200.0));
}
