//! The intermission's tallies counted up tic by tic. Source:
//! `WI_initStats`, `WI_updateStats`.

/// The stage that shows every tally in full and waits for a button.
const DONE: u8 = 10;
const PAUSE_TICS: u32 = 35;
const PERCENT_STEP: i32 = 2;
const SECONDS_STEP: i32 = 3;

/// Kills, items and secrets as percentages, the level time and the par
/// time, each shown once its count starts.
#[derive(Debug)]
pub struct StatsCount {
    targets: [i32; 3],
    seconds: i32,
    par_seconds: Option<i32>,
    counts: [i32; 3],
    count_seconds: i32,
    count_par: i32,
    /// Odd stages pause; 2, 4 and 6 count the percentages and 8 the times.
    stage: u8,
    pause: u32,
}

impl StatsCount {
    pub(crate) fn new(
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
        }
    }

    pub(super) const fn stage(&self) -> u8 {
        self.stage
    }

    pub(crate) fn done(&self) -> bool {
        self.stage == DONE
    }

    /// Shows every tally in full, as a button press during the count does.
    pub(crate) fn finish(&mut self) {
        self.counts = self.targets;
        self.count_seconds = self.seconds;
        self.count_par = self.par_seconds.unwrap_or(-1);
        self.stage = DONE;
    }

    /// Runs one tic and returns whether a tally changed.
    pub(crate) fn tic(&mut self) -> bool {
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
    /// See the [example](crate::Intermission).
    pub fn percent(&self, index: usize) -> Option<u32> {
        shown(*self.counts.get(index)?)
    }

    /// Elapsed whole seconds, when the count is available.
    /// See the [example](crate::Intermission).
    pub fn seconds(&self) -> Option<u32> {
        shown(self.count_seconds)
    }

    /// The par time shown so far; the outer `None` when the map has none.
    /// See the [example](crate::Intermission).
    pub fn par_seconds(&self) -> Option<Option<u32>> {
        self.par_seconds.map(|_| shown(self.count_par))
    }
}

fn shown(count: i32) -> Option<u32> {
    u32::try_from(count).ok()
}

#[cfg(test)]
mod tests;
