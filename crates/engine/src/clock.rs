//! Fixed-step scheduling for discrete world simulation.

/// Longest elapsed interval one advance accepts, matching the player bound.
const MAX_ELAPSED_SECONDS: f64 = 0.25;
/// Fraction of a step treated as reaching it; far above `f64` rounding.
const STEP_BOUNDARY_TOLERANCE: f64 = 1e-9;

/// Seconds in `count` classic 35 Hz tics.
pub(super) fn tics(count: u32) -> f64 {
    f64::from(count) / 35.0
}

/// Fixed simulation steps per second for discrete world state.
///
/// Gameplay runs at [`Self::DEFAULT`], the classic tic. Mover behavior is
/// defined in seconds and map units per second, and tests use other rates to
/// keep it rate-independent. Results are reproducible for a given rate
/// regardless of frame timing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimulationRate(f64);

impl SimulationRate {
    /// Classic Doom's 35 Hz world tic, shared with actors.
    pub const DEFAULT: Self = Self(35.0);
    #[cfg(test)]
    const MIN_HZ: f64 = 10.0;
    #[cfg(test)]
    const MAX_HZ: f64 = 1_000.0;

    /// Accepts a finite rate in `10..=1000` steps per second.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn new(hz: f64) -> Option<Self> {
        (hz.is_finite() && (Self::MIN_HZ..=Self::MAX_HZ).contains(&hz))
            .then_some(Self(hz))
    }

    #[must_use]
    /// Number of fixed simulation steps per second.
    /// See the [example](crate::SectorMovers).
    pub const fn hz(self) -> f64 {
        self.0
    }

    #[must_use]
    /// Duration of one fixed simulation step in seconds.
    /// See the [example](crate::SectorMovers).
    pub fn step_seconds(self) -> f64 {
        1.0 / self.0
    }

    /// Whole steps covering `seconds`, rounded to the nearest step.
    pub(crate) fn steps_for(self, seconds: f64) -> u32 {
        let steps = (seconds * self.0).round();
        if steps.is_finite() && steps >= 0.0 {
            steps.min(f64::from(u32::MAX)) as u32
        } else {
            0
        }
    }
}

impl Default for SimulationRate {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Converts elapsed frame time into whole fixed steps plus a remainder.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FixedStepClock {
    rate: SimulationRate,
    accumulated: f64,
}

impl FixedStepClock {
    pub(crate) const fn new(rate: SimulationRate) -> Self {
        Self { rate, accumulated: 0.0 }
    }

    pub(crate) const fn rate(self) -> SimulationRate {
        self.rate
    }

    /// Accepts elapsed seconds and returns the number of steps now due.
    /// Non-finite or negative input is ignored; long frames are bounded.
    pub(crate) fn advance(&mut self, elapsed_seconds: f64) -> u32 {
        if !elapsed_seconds.is_finite() || elapsed_seconds <= 0.0 {
            return 0;
        }
        let step = self.rate.step_seconds();
        self.accumulated += elapsed_seconds.min(MAX_ELAPSED_SECONDS);
        let due = self.accumulated / step;
        // Rounding in summed frame times must not move a step across an
        // exact step boundary.
        let steps = (due + STEP_BOUNDARY_TOLERANCE).floor();
        self.accumulated = (due - steps).max(0.0) * step;
        steps as u32
    }

    /// Fraction of the next step already elapsed, in `0..1`.
    pub(crate) fn alpha(self) -> f64 {
        (self.accumulated * self.rate.hz()).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_rejects_unusable_values() {
        assert!(SimulationRate::new(f64::NAN).is_none());
        assert!(SimulationRate::new(0.0).is_none());
        assert!(SimulationRate::new(5_000.0).is_none());
        assert_eq!(
            SimulationRate::new(35.0).map(SimulationRate::hz),
            Some(35.0)
        );
    }

    #[test]
    fn classic_durations_are_whole_steps_at_the_default_rate() {
        // Classic doors wait 150 tics of 1/35 s.
        assert_eq!(SimulationRate::DEFAULT.steps_for(150.0 / 35.0), 150);
    }

    #[test]
    fn steps_do_not_depend_on_frame_partition() {
        let rate = SimulationRate::new(35.0).unwrap();
        let mut single = FixedStepClock::new(rate);
        let mut irregular = FixedStepClock::new(rate);
        let whole = single.advance(0.21);
        let parts: u32 = [0.013, 0.031, 0.0005, 0.07, 0.0955, 0.0]
            .into_iter()
            .map(|elapsed| irregular.advance(elapsed))
            .sum();
        assert_eq!(whole, 7);
        assert_eq!(parts, whole);
        assert!((single.alpha() - irregular.alpha()).abs() < 1e-9);
    }

    #[test]
    fn partitions_summing_to_a_step_boundary_reach_it() {
        let mut whole = FixedStepClock::new(SimulationRate::DEFAULT);
        let mut split = FixedStepClock::new(SimulationRate::DEFAULT);
        assert_eq!(whole.advance(0.2), 7);
        let parts: u32 = [0.013, 0.087, 0.04, 0.06]
            .into_iter()
            .map(|elapsed| split.advance(elapsed))
            .sum();
        assert_eq!(parts, 7);
    }

    #[test]
    fn ignores_invalid_elapsed_time_and_bounds_long_frames() {
        let mut clock = FixedStepClock::new(SimulationRate::DEFAULT);
        assert_eq!(clock.advance(f64::INFINITY), 0);
        assert_eq!(clock.advance(-1.0), 0);
        assert_eq!(clock.advance(10.0), 8);
        assert!(clock.alpha() < 1.0);
    }
}
