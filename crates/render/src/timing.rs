//! Per-pass GPU timings from timestamp queries.
//!
//! On a timed frame each pass writes GPU timestamps at its beginning and
//! end. The timestamps are resolved and read back asynchronously with one
//! readback in flight, so timing never stalls a frame; untimed frames in
//! between cost nothing.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const IDLE: u8 = 0;
const MAPPING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

/// Timed passes; each owns a begin and an end query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TimedPass {
    Main = 0,
    Visibility = 1,
    Screen = 2,
}

const PASSES: u32 = 3;
const QUERIES: u32 = PASSES * 2;

/// Accumulated GPU time of one pass.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PassTime {
    pub total_ms: f64,
    pub frames: u32,
}

impl PassTime {
    /// Mean milliseconds per timed frame, when any frame was timed.
    #[must_use]
    pub fn mean_ms(self) -> Option<f64> {
        (self.frames > 0).then(|| self.total_ms / f64::from(self.frames))
    }

    fn add(&mut self, ms: f64) {
        self.total_ms += ms;
        self.frames += 1;
    }
}

/// GPU time per pass, accumulated over the timed frames since the last
/// [`crate::Renderer::take_gpu_timings`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GpuTimings {
    /// The scene or automap pass on frames without surface IDs.
    pub main: PassTime,
    /// The scene pass on frames that also wrote surface IDs.
    pub main_with_ids: PassTime,
    /// The visible-surface reduction.
    pub visibility: PassTime,
    /// Virtual-screen images.
    pub screen: PassTime,
}

/// Which passes ran on a timed frame.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FramePasses {
    pub(super) wrote_ids: bool,
    pub(super) visibility: bool,
    pub(super) screen: bool,
}

pub(super) struct GpuTimer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    staging: wgpu::Buffer,
    state: Arc<AtomicU8>,
    /// Nanoseconds per timestamp tick.
    period: f64,
    enabled: bool,
    timing: bool,
    pending: FramePasses,
    totals: GpuTimings,
}

impl GpuTimer {
    /// A timer for a device created with `Features::TIMESTAMP_QUERY`.
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("Redlink pass timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: QUERIES,
        });
        let size = u64::from(QUERIES) * 8;
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            queries,
            resolve: buffer(
                "Redlink timestamp resolve",
                wgpu::BufferUsages::QUERY_RESOLVE
                    | wgpu::BufferUsages::COPY_SRC,
            ),
            staging: buffer(
                "Redlink timestamp readback",
                wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            ),
            state: Arc::new(AtomicU8::new(IDLE)),
            period: f64::from(queue.get_timestamp_period()),
            enabled: false,
            timing: false,
            pending: FramePasses::default(),
            totals: GpuTimings::default(),
        }
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Decides whether this frame is timed.
    pub(super) fn begin_frame(&mut self) {
        self.timing =
            self.enabled && self.state.load(Ordering::Acquire) == IDLE;
    }

    /// Timestamp writes for `pass` on a timed frame.
    pub(super) fn render_writes(
        &self,
        pass: TimedPass,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.render_writes_part(pass, true, true)
    }

    /// Timestamp writes for a render pass that begins or ends `pass`, when
    /// `pass` spans several render passes.
    pub(super) fn render_writes_part(
        &self,
        pass: TimedPass,
        begins: bool,
        ends: bool,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let begin = pass as u32 * 2;
        (self.timing && (begins || ends)).then_some(
            wgpu::RenderPassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: begins.then_some(begin),
                end_of_pass_write_index: ends.then_some(begin + 1),
            },
        )
    }

    pub(super) fn compute_writes(
        &self,
    ) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let begin = TimedPass::Visibility as u32 * 2;
        self.timing.then_some(wgpu::ComputePassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(begin),
            end_of_pass_write_index: Some(begin + 1),
        })
    }

    /// Resolves a timed frame's timestamps after its passes.
    pub(super) fn resolve(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        passes: FramePasses,
    ) {
        if !self.timing {
            return;
        }
        self.pending = passes;
        encoder.resolve_query_set(&self.queries, 0..QUERIES, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.staging, 0, None);
    }

    /// Starts reading back a timed frame after submission.
    pub(super) fn end_frame(&mut self) {
        if !std::mem::take(&mut self.timing) {
            return;
        }
        self.state.store(MAPPING, Ordering::Release);
        let flag = Arc::clone(&self.state);
        self.staging.map_async(wgpu::MapMode::Read, .., move |result| {
            flag.store(
                if result.is_ok() { READY } else { FAILED },
                Ordering::Release,
            );
        });
    }

    /// Adds a completed readback to the totals without blocking. Called
    /// every frame so that every completed readback is counted.
    pub(super) fn collect(&mut self, device: &wgpu::Device) {
        if !self.enabled && self.state.load(Ordering::Acquire) == IDLE {
            return;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        match self.state.load(Ordering::Acquire) {
            READY => {
                if let Ok(bytes) = self.staging.get_mapped_range(..) {
                    let ticks: Vec<u64> = bytes
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .map(|tick| u64::from_le_bytes(*tick))
                        .collect();
                    add_frame(
                        &mut self.totals,
                        &ticks,
                        self.period,
                        self.pending,
                    );
                }
                self.staging.unmap();
                self.state.store(IDLE, Ordering::Release);
            }
            FAILED => self.state.store(IDLE, Ordering::Release),
            _ => {}
        }
    }

    /// Returns and resets the totals.
    pub(super) fn take(&mut self) -> GpuTimings {
        std::mem::take(&mut self.totals)
    }
}

/// Adds one timed frame's passes to `totals`; `period` is nanoseconds per
/// tick. Passes that did not run, or whose clock went backwards, are
/// skipped.
fn add_frame(
    totals: &mut GpuTimings,
    ticks: &[u64],
    period: f64,
    passes: FramePasses,
) {
    let ms = |pass: TimedPass| {
        let begin = ticks.get(pass as usize * 2)?;
        let end = ticks.get(pass as usize * 2 + 1)?;
        Some(end.checked_sub(*begin)? as f64 * period / 1.0e6)
    };
    if let Some(main) = ms(TimedPass::Main) {
        if passes.wrote_ids {
            totals.main_with_ids.add(main);
        } else {
            totals.main.add(main);
        }
    }
    if let Some(time) = ms(TimedPass::Visibility).filter(|_| passes.visibility)
    {
        totals.visibility.add(time);
    }
    if let Some(time) = ms(TimedPass::Screen).filter(|_| passes.screen) {
        totals.screen.add(time);
    }
}

#[cfg(test)]
mod tests;
