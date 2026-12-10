//! The intermission's tallies counted up tic by tic. Source:
//! `WI_initStats`, `WI_updateStats`.

const TICS_PER_SECOND: f32 = 35.0;
/// The stage that shows every tally in full and waits for a button.
const DONE: u8 = 10;
const PAUSE_TICS: u32 = 35;
const PERCENT_STEP: i32 = 2;
const SECONDS_STEP: i32 = 3;

/// Kills, items and secrets as percentages, the level time and the par
/// time, each shown once its count starts.
pub(super) struct StatsCount {
    targets: [i32; 3],
    seconds: i32,
    par_seconds: Option<i32>,
    counts: [i32; 3],
    count_seconds: i32,
    count_par: i32,
    /// Odd stages pause; 2, 4 and 6 count the percentages and 8 the times.
    stage: u8,
    pause: u32,
    pending_seconds: f32,
}

impl StatsCount {
    pub(super) fn new(
        percents: [u32; 3],
        seconds: u32,
        par_seconds: Option<u32>,
    ) -> Self {
        let clamp = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
        Self {
            targets: percents.map(clamp),
            seconds: clamp(seconds),
            par_seconds: par_seconds.map(clamp),
            counts: [-1; 3],
            count_seconds: -1,
            count_par: -1,
            stage: 1,
            pause: PAUSE_TICS,
            pending_seconds: 0.0,
        }
    }

    pub(super) fn done(&self) -> bool {
        self.stage == DONE
    }

    /// Shows every tally in full, as a button press during the count does.
    pub(super) fn finish(&mut self) {
        self.counts = self.targets;
        self.count_seconds = self.seconds;
        self.count_par = self.par_seconds.unwrap_or(-1);
        self.stage = DONE;
    }

    /// Runs the tics in `elapsed` and returns whether a tally changed.
    pub(super) fn advance(&mut self, elapsed: f32) -> bool {
        self.pending_seconds += elapsed;
        let mut changed = false;
        while self.pending_seconds >= 1.0 / TICS_PER_SECOND && !self.done() {
            self.pending_seconds -= 1.0 / TICS_PER_SECOND;
            changed |= self.tic();
        }
        changed
    }

    fn tic(&mut self) -> bool {
        match self.stage {
            2 | 4 | 6 => {
                let index = usize::from(self.stage / 2 - 1);
                let (Some(&target), Some(count)) =
                    (self.targets.get(index), self.counts.get_mut(index))
                else {
                    return false;
                };
                *count = (*count + PERCENT_STEP).min(target);
                if *count >= target {
                    self.stage += 1;
                }
                true
            }
            8 => {
                self.count_seconds =
                    (self.count_seconds + SECONDS_STEP).min(self.seconds);
                let par = self.par_seconds.unwrap_or(0);
                self.count_par = (self.count_par + SECONDS_STEP).min(par);
                if self.count_par >= par && self.count_seconds >= self.seconds {
                    self.stage += 1;
                }
                true
            }
            _ => {
                self.pause -= 1;
                if self.pause == 0 {
                    self.stage += 1;
                    self.pause = PAUSE_TICS;
                }
                false
            }
        }
    }

    /// The kills, items or secrets percentage shown so far.
    pub(super) fn percent(&self, index: usize) -> Option<u32> {
        shown(*self.counts.get(index)?)
    }

    pub(super) fn seconds(&self) -> Option<u32> {
        shown(self.count_seconds)
    }

    /// The par time shown so far; the outer `None` when the map has none.
    pub(super) fn par_seconds(&self) -> Option<Option<u32>> {
        self.par_seconds.map(|_| shown(self.count_par))
    }
}

fn shown(count: i32) -> Option<u32> {
    u32::try_from(count).ok()
}

#[cfg(test)]
mod tests {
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
}
