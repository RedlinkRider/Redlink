//! Frame-time statistics for `--frame-stats` measurement runs.

use std::fmt;
use std::fmt::Write as _;
use std::time::Duration;
use web_time::Instant;

use glam::Vec3;
use redlink_render::{CullingStats, GpuTimings, OcclusionSample, PassTime};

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

/// Whether and how `--frame-stats` measures frames.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FrameMeasurement {
    #[default]
    Off,
    /// The view stays where the game leaves it.
    Still,
    /// The view turns after each summary.
    Turning,
}

impl FrameMeasurement {
    pub(crate) const fn enabled(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// Collects frame times and summarizes them once per interval.
#[derive(Debug)]
pub(crate) struct FrameStats {
    interval: Duration,
    started: Instant,
    /// Frame times of the current interval, in milliseconds.
    frames: Vec<f64>,
    /// Surface size of the interval's first frame, and whether it changed.
    surface: Option<([u32; 2], bool)>,
    /// Whether the view turns after each summary.
    turns_view: bool,
}

impl FrameStats {
    pub(crate) fn new(
        now: Instant,
        interval: Duration,
        turns_view: bool,
    ) -> Self {
        Self {
            interval,
            started: now,
            frames: Vec::new(),
            surface: None,
            turns_view,
        }
    }

    /// Whether the view turns by [`VIEW_TURN_RADIANS`] after each summary.
    pub(crate) const fn turns_view(&self) -> bool {
        self.turns_view
    }

    /// Records one frame that took `frame` on a surface of `size`. Returns
    /// the interval's summary and starts the next interval once `interval`
    /// has passed.
    pub(crate) fn record(
        &mut self,
        now: Instant,
        frame: Duration,
        size: [u32; 2],
    ) -> Option<FrameSummary> {
        self.frames.push(frame.as_secs_f64() * 1000.0);
        let (first, resized) = self.surface.get_or_insert((size, false));
        *resized |= *first != size;
        let seconds = now.duration_since(self.started);
        if seconds < self.interval {
            return None;
        }
        self.started = now;
        let summary =
            summarize(&mut self.frames, seconds.as_secs_f64()).map(|summary| {
                FrameSummary {
                    surface: self.surface.unwrap_or_default(),
                    ..summary
                }
            });
        self.frames.clear();
        self.surface = None;
        summary
    }
}

/// The turn after each summary; eight turns face every way once.
pub(crate) const VIEW_TURN_RADIANS: f32 = std::f32::consts::FRAC_PI_4;

/// Frame times over one interval, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameSummary {
    pub(crate) frames: usize,
    pub(crate) seconds: f64,
    pub(crate) mean: f64,
    pub(crate) p50: f64,
    pub(crate) p95: f64,
    pub(crate) p99: f64,
    pub(crate) max: f64,
    /// Surface size at the interval's start, and whether it changed.
    pub(crate) surface: ([u32; 2], bool),
}

impl fmt::Display for FrameSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} frames in {:.1} s ({:.0} fps); frame ms: mean {:.2}, \
             p50 {:.2}, p95 {:.2}, p99 {:.2}, max {:.2}; surface {}x{}{}",
            self.frames,
            self.seconds,
            self.frames as f64 / self.seconds.max(f64::EPSILON),
            self.mean,
            self.p50,
            self.p95,
            self.p99,
            self.max,
            self.surface.0[0],
            self.surface.0[1],
            if self.surface.1 { " (resized during interval)" } else { "" },
        )
    }
}

/// Durations of consecutive startup phases, for `--frame-stats`.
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

/// Describes mean GPU time per pass, or that the device cannot time.
pub(crate) fn gpu_report(timings: Option<GpuTimings>) -> String {
    let Some(timings) = timings else {
        return "GPU timing unsupported by this device".to_owned();
    };
    let mut report = String::from("GPU ms per timed frame:");
    for (name, pass) in [
        ("main", timings.main),
        ("main+IDs", timings.main_with_ids),
        ("visibility", timings.visibility),
        ("screen", timings.screen),
    ] {
        let PassTime { frames, .. } = pass;
        match pass.mean_ms() {
            Some(mean) => {
                let _ = write!(report, " {name} {mean:.3} (n={frames})");
            }
            None => {
                let _ = write!(report, " {name} -");
            }
        }
    }
    report
}

/// The map angle the view faces, in whole degrees counterclockwise from
/// east, as classic Doom measures angles.
pub(crate) fn heading_report(forward: Option<Vec3>) -> String {
    forward.map_or_else(
        || "heading -".to_owned(),
        |forward| {
            let degrees = (-forward.z).atan2(forward.x).to_degrees();
            format!("heading {:.0}°", degrees.rem_euclid(360.0))
        },
    )
}

/// Describes the mean scene culling work per frame that drew the scene.
pub(crate) fn culling_report(stats: CullingStats) -> String {
    if stats.frames == 0 {
        return "culling: no scene frames".to_owned();
    }
    let frames = stats.frames as f64;
    let per_frame = |total: u64| total as f64 / frames;
    if stats.gpu_frames > 0 {
        return format!(
            "culling per frame: GPU in {} of {} frames, {:.0} clusters, \
             {:.0} draws, recording {:.3} ms",
            stats.gpu_frames,
            stats.frames,
            per_frame(stats.clusters_tested),
            per_frame(stats.draws),
            stats.record_time.as_secs_f64() * 1e3 / frames,
        );
    }
    format!(
        "culling per frame: {:.0} of {:.0} clusters, {:.0} draws, \
         {:.1}% of indices, recording {:.3} ms",
        per_frame(stats.clusters_drawn),
        per_frame(stats.clusters_tested),
        per_frame(stats.draws),
        100.0 * stats.indices_drawn as f64 / stats.indices_total.max(1) as f64,
        stats.record_time.as_secs_f64() * 1e3 / frames,
    )
}

/// Describes one occlusion probe of the interval's view.
pub(crate) fn occlusion_report(sample: Option<OcclusionSample>) -> String {
    let Some(sample) = sample else {
        return "occlusion probe: no sample".to_owned();
    };
    let percent =
        |part: u64, whole: u64| 100.0 * part as f64 / whole.max(1) as f64;
    format!(
        "occlusion probe: {} of {} frustum-visible clusters visible, \
         {:.1}% of their indices; {:.1}% hidden",
        sample.visible_clusters,
        sample.clusters,
        percent(sample.visible_indices, sample.indices),
        percent(sample.indices - sample.visible_indices, sample.indices),
    )
}

/// Summarizes frame times with nearest-rank percentiles; `None` without
/// frames.
fn summarize(frames: &mut [f64], seconds: f64) -> Option<FrameSummary> {
    frames.sort_by(f64::total_cmp);
    let count = frames.len();
    let rank = |percent: usize| {
        let index = (count * percent).div_ceil(100).saturating_sub(1);
        frames.get(index).copied()
    };
    Some(FrameSummary {
        frames: count,
        seconds,
        mean: frames.iter().sum::<f64>() / count as f64,
        p50: rank(50)?,
        p95: rank(95)?,
        p99: rank(99)?,
        max: *frames.last()?,
        surface: ([0, 0], false),
    })
}

#[cfg(test)]
mod tests;
