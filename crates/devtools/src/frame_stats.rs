//! Frame-time statistics for `redlink dev frame-stats` runs.

use std::fmt;
use std::fmt::Write as _;
use std::time::Duration;

use glam::Vec3;
use redlink_render::{CullingStats, GpuTimings, OcclusionSample, PassTime};
use web_time::Instant;

/// Collects frame times and summarizes them once per interval.
#[derive(Debug)]
pub struct FrameStats {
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
    pub fn new(now: Instant, interval: Duration, turns_view: bool) -> Self {
        Self {
            interval,
            started: now,
            frames: Vec::new(),
            surface: None,
            turns_view,
        }
    }

    /// Whether the view turns by [`VIEW_TURN_RADIANS`] after each summary.
    pub const fn turns_view(&self) -> bool {
        self.turns_view
    }

    /// Records one frame that took `frame` on a surface of `size`. Returns
    /// the interval's summary and starts the next interval once `interval`
    /// has passed.
    pub fn record(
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
pub const VIEW_TURN_RADIANS: f32 = std::f32::consts::FRAC_PI_4;

/// Frame times over one interval, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSummary {
    pub frames: usize,
    pub seconds: f64,
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
    /// Surface size at the interval's start, and whether it changed.
    pub surface: ([u32; 2], bool),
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

/// Describes mean GPU time per pass, or that the device cannot time.
pub fn gpu_report(timings: Option<GpuTimings>) -> String {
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
pub fn heading_report(forward: Option<Vec3>) -> String {
    forward.map_or_else(
        || "heading -".to_owned(),
        |forward| {
            let degrees = (-forward.z).atan2(forward.x).to_degrees();
            format!("heading {:.0}°", degrees.rem_euclid(360.0))
        },
    )
}

/// Describes the mean scene culling work per frame that drew the scene.
pub fn culling_report(stats: CullingStats) -> String {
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

/// The mean scene work per frame in one short line for the screen; empty when
/// no frame drew a scene.
pub fn renderer_line(backend: &str, stats: CullingStats) -> String {
    if stats.frames == 0 {
        return String::new();
    }
    let per_frame = |total: u64| total as f64 / stats.frames as f64;
    let tested = per_frame(stats.clusters_tested);
    let draws = per_frame(stats.draws);
    if stats.gpu_frames > 0 {
        return format!(
            "{backend}: {tested:.0} clusters, GPU culled, {draws:.0} draws"
        );
    }
    let drawn = per_frame(stats.clusters_drawn);
    format!("{backend}: {drawn:.0}/{tested:.0} clusters, {draws:.0} draws")
}

/// Describes one occlusion probe of the interval's view.
pub fn occlusion_report(sample: Option<OcclusionSample>) -> String {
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
