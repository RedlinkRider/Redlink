//! View culling of scene clusters on the GPU: a compute pass tests every
//! cluster against the view frustum and writes the draws of the visible
//! ones, which each batch then draws with a single call.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::Vec4;

use super::culling::SceneCulling;

const SHADER: &str = include_str!("gpu_culling.wgsl");
const WORKGROUP_SIZE: u32 = 64;
/// Bytes of one `DrawIndexedIndirectArgs`.
const DRAW_BYTES: u64 = 20;

/// Must match `Cluster` in gpu_culling.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct GpuCluster {
    min: [f32; 3],
    first_index: u32,
    max: [f32; 3],
    index_count: u32,
    batch: u32,
    batch_start: u32,
    _padding: [u32; 2],
}

pub(crate) struct GpuCullingPipeline(wgpu::ComputePipeline);

impl GpuCullingPipeline {
    /// The feature GPU culling needs; scenes are culled on the CPU without.
    pub(crate) const FEATURE: wgpu::Features =
        wgpu::Features::MULTI_DRAW_INDIRECT_COUNT;

    pub(crate) fn new(device: &wgpu::Device) -> Option<Self> {
        if !device.features().contains(Self::FEATURE) {
            return None;
        }
        let shader =
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Redlink GPU culling shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        Some(Self(device.create_compute_pipeline(
            &wgpu::ComputePipelineDescriptor {
                label: Some("Redlink GPU culling pipeline"),
                layout: None,
                module: &shader,
                entry_point: Some("cull"),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                cache: None,
            },
        )))
    }
}

/// GPU culling buffers of one scene.
pub(super) struct GpuCulling {
    planes: wgpu::Buffer,
    clusters: wgpu::Buffer,
    draws: wgpu::Buffer,
    /// Visible draws per batch.
    counts: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// Whether `clusters` lacks the latest plane heights.
    stale: bool,
}

impl GpuCulling {
    /// Buffers for the clusters of `culling`, or `None` without clusters.
    pub(super) fn new(
        device: &wgpu::Device,
        pipeline: &GpuCullingPipeline,
        culling: &SceneCulling,
    ) -> Option<Self> {
        let clusters = culling.cluster_count() as u64;
        if clusters == 0 {
            return None;
        }
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let planes = buffer(
            "Redlink GPU culling planes",
            std::mem::size_of::<[Vec4; 5]>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let cluster_buffer = buffer(
            "Redlink GPU culling clusters",
            clusters * std::mem::size_of::<GpuCluster>() as u64,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );
        let draws = buffer(
            "Redlink GPU culling draws",
            clusters * DRAW_BYTES,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
        );
        let counts = buffer(
            "Redlink GPU culling counts",
            culling.batch_count() as u64 * 4,
            wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_DST,
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink GPU culling bindings"),
            layout: &pipeline.0.get_bind_group_layout(0),
            entries: &[
                entry(0, &planes),
                entry(1, &cluster_buffer),
                entry(2, &draws),
                entry(3, &counts),
            ],
        });
        Some(Self {
            planes,
            clusters: cluster_buffer,
            draws,
            counts,
            bind_group,
            stale: true,
        })
    }

    /// Uploads the cluster bounds again before the next culling pass.
    pub(super) const fn invalidate_bounds(&mut self) {
        self.stale = true;
    }

    /// Records the culling pass whose draws [`Self::draw`] submits.
    pub(super) fn record(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        pipeline: &GpuCullingPipeline,
        culling: &SceneCulling,
    ) {
        if std::mem::take(&mut self.stale) {
            queue.write_buffer(
                &self.clusters,
                0,
                bytemuck::cast_slice(&gpu_clusters(culling)),
            );
        }
        // Without a view, planes every point passes keep everything.
        let planes = culling
            .frustum_planes()
            .unwrap_or([Vec4::W; 5])
            .map(|plane| plane.to_array());
        queue.write_buffer(&self.planes, 0, bytemuck::cast_slice(&planes));
        encoder.clear_buffer(&self.counts, 0, None);
        let mut pass =
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Redlink GPU culling pass"),
                timestamp_writes: None,
            });
        pass.set_pipeline(&pipeline.0);
        pass.set_bind_group(0, &self.bind_group, &[]);
        let clusters = culling.cluster_count() as u32;
        pass.dispatch_workgroups(clusters.div_ceil(WORKGROUP_SIZE), 1, 1);
    }

    /// Draws the visible ones of `clusters`, which are those of `batch`.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        batch: usize,
        clusters: &Range<usize>,
    ) {
        pass.multi_draw_indexed_indirect_count(
            &self.draws,
            clusters.start as u64 * DRAW_BYTES,
            &self.counts,
            batch as u64 * 4,
            clusters.len() as u32,
        );
    }
}

fn gpu_clusters(culling: &SceneCulling) -> Vec<GpuCluster> {
    culling
        .cluster_boxes()
        .map(|(cluster, [low, high])| GpuCluster {
            min: [cluster.min[0], low, cluster.min[1]],
            first_index: cluster.first_index,
            max: [cluster.max[0], high, cluster.max[1]],
            index_count: cluster.index_count,
            batch: cluster.batch as u32,
            batch_start: culling.batch_cluster_range(cluster.batch).start
                as u32,
            _padding: [0; 2],
        })
        .collect()
}

fn entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: buffer.as_entire_binding() }
}

#[cfg(test)]
mod tests;
