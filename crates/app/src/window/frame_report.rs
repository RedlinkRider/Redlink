//! The `redlink dev frame-stats` hook: frame summaries printed while playing.

use std::io::{self, Write};
use std::time::Duration;

use glam::Vec3;
use redlink_devtools::frame_stats::{self, FrameStats};
use redlink_render::Renderer;
use web_time::Instant;

/// How often a summary is printed.
const INTERVAL: Duration = Duration::from_secs(5);

pub(super) struct FrameReport {
    stats: FrameStats,
    visibility_samples: u64,
    fires: bool,
    god: bool,
    phases: crate::session::PhaseTimes,
    phase_frames: u32,
}

impl FrameReport {
    pub(super) fn new(turns_view: bool, fires: bool, god: bool) -> Self {
        Self {
            stats: FrameStats::new(Instant::now(), INTERVAL, turns_view),
            visibility_samples: 0,
            fires,
            god,
            phases: crate::session::PhaseTimes::default(),
            phase_frames: 0,
        }
    }

    /// Adds one frame's CPU time per phase.
    pub(super) fn add_phases(&mut self, phases: crate::session::PhaseTimes) {
        self.phases.simulation += phases.simulation;
        self.phases.sprites += phases.sprites;
        self.phase_frames += 1;
    }

    /// Whether player one holds fire throughout.
    pub(super) const fn fires(&self) -> bool {
        self.fires
    }

    /// Whether player one plays in god mode.
    pub(super) const fn god(&self) -> bool {
        self.god
    }

    /// Records one frame and prints a summary once per interval. Returns
    /// the turn to add to the view after a summary.
    pub(super) fn record(
        &mut self,
        now: Instant,
        frame_time: Duration,
        renderer: &mut Renderer<'_>,
        view_forward: Option<Vec3>,
        fight: impl FnOnce() -> Option<(usize, bool)>,
    ) -> io::Result<Option<f32>> {
        let surface = renderer.surface_size();
        let Some(summary) =
            self.stats.record(now, frame_time, [surface.width, surface.height])
        else {
            return Ok(None);
        };
        let samples = renderer.visibility_samples();
        let fight = fight().map_or_else(String::new, |(missiles, alive)| {
            let player = if alive { "alive" } else { "dead" };
            format!("; {missiles} missiles in flight, player {player}")
        });
        let per_frame = |time: Duration| {
            time.as_secs_f64() * 1000.0 / f64::from(self.phase_frames.max(1))
        };
        let phases = format!(
            "CPU ms per frame: simulation {:.2}, sprites {:.2}",
            per_frame(self.phases.simulation),
            per_frame(self.phases.sprites),
        );
        self.phases = crate::session::PhaseTimes::default();
        self.phase_frames = 0;
        writeln!(
            io::stdout().lock(),
            "frame stats: {summary}; {}{fight}; visibility samples: {}\n  \
             {phases}\n  {}\n  {}\n  {}",
            frame_stats::heading_report(view_forward),
            samples - self.visibility_samples,
            frame_stats::gpu_report(renderer.take_gpu_timings()),
            frame_stats::culling_report(renderer.take_culling_stats()),
            frame_stats::occlusion_report(renderer.take_occlusion_sample()),
        )?;
        self.visibility_samples = samples;
        renderer.request_occlusion_sample();
        Ok(self.stats.turns_view().then_some(frame_stats::VIEW_TURN_RADIANS))
    }
}
