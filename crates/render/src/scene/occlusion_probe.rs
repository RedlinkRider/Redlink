//! Diagnostic measurement of how much frustum-visible scene geometry the
//! finished depth buffer hides.
//!
//! On request, every cluster that passed frustum culling is drawn again
//! depth-only, without depth writes, inside its own occlusion query. A
//! cluster with no passing sample was entirely hidden. The result bounds
//! what occlusion culling at cluster granularity could reject. Results are
//! read back asynchronously with one readback in flight.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const IDLE: u8 = 0;
const MAPPING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

/// Queries in one query set; wgpu allows at most 4,096.
const QUERIES_PER_SET: usize = 4_096;
/// Bytes of one resolved occlusion query.
const QUERY_BYTES: u64 = 8;

/// Frustum-visible clusters of one frame and how many the depth buffer
/// left visible.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OcclusionSample {
    /// Clusters that passed frustum culling.
    pub clusters: u64,
    /// Of those, clusters with at least one sample in front of the stored
    /// depth.
    pub visible_clusters: u64,
    /// Indices of the clusters that passed frustum culling.
    pub indices: u64,
    /// Indices of the visible clusters.
    pub visible_indices: u64,
}

/// Summarizes resolved sample counts of clusters with index `ranges`.
pub(super) fn summarize(
    ranges: &[Range<u32>],
    samples: &[u64],
) -> OcclusionSample {
    let mut sample = OcclusionSample::default();
    for (range, passed) in ranges.iter().zip(samples) {
        let indices = u64::from(range.end - range.start);
        sample.clusters += 1;
        sample.indices += indices;
        if *passed > 0 {
            sample.visible_clusters += 1;
            sample.visible_indices += indices;
        }
    }
    sample
}

pub(super) struct OcclusionProbe {
    query_sets: Vec<wgpu::QuerySet>,
    resolve: wgpu::Buffer,
    staging: wgpu::Buffer,
    state: Arc<AtomicU8>,
    requested: bool,
    /// Index ranges of the clusters the recorded or in-flight frame tests.
    ranges: Vec<Range<u32>>,
    recorded: bool,
}

/// What one probe pass draws with.
pub(super) struct ProbeTargets<'a> {
    pub(super) depth: &'a wgpu::TextureView,
    pub(super) viewport: (u32, u32, u32, u32),
    pub(super) pipeline: &'a wgpu::RenderPipeline,
    pub(super) camera: &'a wgpu::BindGroup,
    pub(super) vertices: &'a wgpu::Buffer,
    pub(super) indices: &'a wgpu::Buffer,
}

impl OcclusionProbe {
    /// A probe able to test up to `clusters` clusters per frame.
    pub(super) fn new(device: &wgpu::Device, clusters: usize) -> Self {
        let clusters = clusters.max(1);
        let query_sets = (0..clusters.div_ceil(QUERIES_PER_SET))
            .map(|set| {
                let count = (clusters - set * QUERIES_PER_SET)
                    .min(QUERIES_PER_SET) as u32;
                device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("Redlink occlusion probe queries"),
                    ty: wgpu::QueryType::Occlusion,
                    count,
                })
            })
            .collect();
        let bytes = clusters as u64 * QUERY_BYTES;
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink occlusion probe results"),
            size: bytes,
            usage: wgpu::BufferUsages::QUERY_RESOLVE
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink occlusion probe readback"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            query_sets,
            resolve,
            staging,
            state: Arc::new(AtomicU8::new(IDLE)),
            requested: false,
            ranges: Vec::new(),
            recorded: false,
        }
    }

    pub(super) const fn request(&mut self) {
        self.requested = true;
    }

    /// Whether this frame should be probed: requested, with no readback in
    /// flight.
    pub(super) fn wants_frame(&self) -> bool {
        self.requested && self.state.load(Ordering::Acquire) == IDLE
    }

    /// The cluster ranges to test, filled by the caller before
    /// [`Self::record`].
    pub(super) const fn ranges_mut(&mut self) -> &mut Vec<Range<u32>> {
        &mut self.ranges
    }

    /// Records the probe passes and the copy of their results after the
    /// scene pass has finished its depth buffer.
    pub(super) fn record(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &ProbeTargets<'_>,
    ) {
        let capacity = self.query_sets.len() * QUERIES_PER_SET;
        self.ranges.truncate(capacity);
        for (set, chunk) in
            self.query_sets.iter().zip(self.ranges.chunks(QUERIES_PER_SET))
        {
            let mut pass =
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Redlink occlusion probe pass"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(
                        wgpu::RenderPassDepthStencilAttachment {
                            view: targets.depth,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        },
                    ),
                    timestamp_writes: None,
                    occlusion_query_set: Some(set),
                    multiview_mask: None,
                });
            let (x, y, width, height) = targets.viewport;
            pass.set_viewport(
                x as f32,
                y as f32,
                width as f32,
                height as f32,
                0.0,
                1.0,
            );
            pass.set_pipeline(targets.pipeline);
            pass.set_bind_group(0, targets.camera, &[]);
            pass.set_vertex_buffer(0, targets.vertices.slice(..));
            pass.set_index_buffer(
                targets.indices.slice(..),
                wgpu::IndexFormat::Uint32,
            );
            for (query, range) in (0_u32..).zip(chunk) {
                pass.begin_occlusion_query(query);
                pass.draw_indexed(range.clone(), 0, 0..1);
                pass.end_occlusion_query();
            }
        }
        for (index, (set, chunk)) in self
            .query_sets
            .iter()
            .zip(self.ranges.chunks(QUERIES_PER_SET))
            .enumerate()
        {
            encoder.resolve_query_set(
                set,
                0..chunk.len() as u32,
                &self.resolve,
                (index * QUERIES_PER_SET) as u64 * QUERY_BYTES,
            );
        }
        if !self.ranges.is_empty() {
            encoder.copy_buffer_to_buffer(
                &self.resolve,
                0,
                &self.staging,
                0,
                self.ranges.len() as u64 * QUERY_BYTES,
            );
        }
        self.requested = false;
        self.recorded = true;
    }

    /// Starts the readback of a recorded frame after submission.
    pub(super) fn end_frame(&mut self) {
        if !std::mem::take(&mut self.recorded) {
            return;
        }
        self.state.store(MAPPING, Ordering::Release);
        let flag = Arc::clone(&self.state);
        self.staging.map_async(wgpu::MapMode::Read, .., move |result| {
            let next = if result.is_ok() { READY } else { FAILED };
            flag.store(next, Ordering::Release);
        });
    }

    /// A completed sample, without blocking.
    pub(super) fn collect(
        &mut self,
        device: &wgpu::Device,
    ) -> Option<OcclusionSample> {
        // A failed poll leaves the readback pending until a later call.
        let _ = device.poll(wgpu::PollType::Poll);
        match self.state.load(Ordering::Acquire) {
            READY => {
                let sample =
                    self.staging.get_mapped_range(..).ok().map(|bytes| {
                        let samples: Vec<u64> = bytes
                            .as_chunks::<8>()
                            .0
                            .iter()
                            .map(|value| u64::from_le_bytes(*value))
                            .collect();
                        summarize(&self.ranges, &samples)
                    });
                self.staging.unmap();
                self.state.store(IDLE, Ordering::Release);
                sample
            }
            FAILED => {
                self.state.store(IDLE, Ordering::Release);
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
