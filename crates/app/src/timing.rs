//! Startup phase timing and the on-screen frame-rate counter.

use std::fmt;
use std::time::Duration;
use web_time::Instant;

/// Whether and how `redlink dev frame-stats` measures frames.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FrameMeasurement {
    #[default]
    Off,
    #[cfg(feature = "devtools")]
    On {
        /// The view turns after each summary.
        turn: bool,
        /// Player one holds fire.
        fire: bool,
        /// Player one plays in god mode.
        god: bool,
    },
}

impl FrameMeasurement {
    pub(crate) const fn enabled(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// A short interval frame-rate estimate for the on-screen counter.
#[derive(Debug)]
pub(crate) struct FpsCounter {
    elapsed: Duration,
    frames: u64,
}

impl Default for FpsCounter {
    fn default() -> Self {
        Self { elapsed: Duration::ZERO, frames: 0 }
    }
}

impl FpsCounter {
    /// Records a presented frame and returns a fresh estimate every 250 ms.
    pub(crate) fn record(&mut self, frame: Duration) -> Option<u32> {
        const UPDATE_INTERVAL: Duration = Duration::from_millis(250);

        self.elapsed = self.elapsed.saturating_add(frame);
        self.frames = self.frames.saturating_add(1);
        if self.elapsed < UPDATE_INTERVAL {
            return None;
        }
        let fps = (self.frames as f64 / self.elapsed.as_secs_f64()).round();
        self.elapsed = Duration::ZERO;
        self.frames = 0;
        Some(fps as u32)
    }
}

/// Durations of consecutive startup phases, for frame statistics.
#[derive(Clone, Debug)]
pub(crate) struct StartupPhases {
    last: Instant,
    phases: Vec<(&'static str, Duration)>,
}

impl StartupPhases {
    pub(crate) const fn new(now: Instant) -> Self {
        Self { last: now, phases: Vec::new() }
    }

    /// Ends the phase `name`, which ran since the previous mark.
    pub(crate) fn mark(&mut self, name: &'static str, now: Instant) {
        self.phases.push((name, now.saturating_duration_since(self.last)));
        self.last = now;
    }
}

impl fmt::Display for StartupPhases {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("startup ms:")?;
        for (name, duration) in &self.phases {
            write!(formatter, " {name} {:.1}", duration.as_secs_f64() * 1e3)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
