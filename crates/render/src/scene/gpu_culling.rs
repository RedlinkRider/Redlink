//! View culling of scene clusters on the GPU.
//!
//! Each frame a compute pass tests every cluster's bounds against the view
//! frustum and writes indexed indirect draws. The scene pass then draws each
//! batch's clusters with one multi-draw call, so CPU work no longer depends
//! on how many clusters a batch has. Where the device can take the draw
//! count from a buffer, the pass packs each batch's visible draws together
//! and counts them; otherwise each cluster keeps a draw, empty when out of
//! view.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::Vec4;
use wgpu::util::DeviceExt;

use super::culling::SceneCulling;

const WORKGROUP_SIZE: u32 = 64;
/// Bytes of one `DrawIndexedIndirectArgs`.
const DRAW_BYTES: u64 = 20;

/// Where scene clusters are culled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpuCullingMode {
    /// On the CPU, against the view frustum.
    #[default]
    Off,
    /// On the GPU, against the view frustum.
    Frustum,
    /// On the GPU, against the view frustum and the depth already drawn.
    Occlusion,
}

/// Cluster bounds as the culling shader reads them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct GpuCluster {
    min: [f32; 3],
    first_index: u32,
    max: [f32; 3],
    index_count: u32,
    batch: u32,
    batch_start: u32,
    _padding: [u32; 2],
}

/// Must match `View` in gpu_culling.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct CullingView {
    planes: [[f32; 4]; 5],
    cluster_count: u32,
    compact: u32,
    _padding: [u32; 2],
}

/// The culling compute pipeline, created once per device.
pub(crate) struct GpuCullingPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl GpuCullingPipeline {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink GPU culling bindings"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    storage(1, true),
                    storage(2, false),
                    storage(3, false),
                ],
            });
        let shader =
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Redlink GPU culling shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        let pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Redlink GPU culling layout"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
        let pipeline =
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Redlink GPU culling pipeline"),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some("cull"),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                cache: None,
            });
        Self { layout, pipeline }
    }
}

pub(super) const SHADER: &str = include_str!("gpu_culling.wgsl");

/// Per-scene buffers of GPU culling.
pub(super) struct GpuCulling {
    view: wgpu::Buffer,
    clusters: wgpu::Buffer,
    draws: wgpu::Buffer,
    /// Visible draws per batch; present when compacting.
    counts: Option<wgpu::Buffer>,
    bind_group: wgpu::BindGroup,
    cluster_count: u32,
    /// Bounds revision last uploaded.
    uploaded: Option<u64>,
    staging: Vec<GpuCluster>,
}

impl GpuCulling {
    /// Buffers for `culling`'s clusters, or `None` without clusters.
    pub(super) fn new(
        device: &wgpu::Device,
        pipeline: &GpuCullingPipeline,
        culling: &SceneCulling,
    ) -> Option<Self> {
        let count = culling.cluster_count();
        let cluster_count = u32::try_from(count).ok().filter(|n| *n > 0)?;
        let compact = device
            .features()
            .contains(wgpu::Features::MULTI_DRAW_INDIRECT_COUNT);
        let count_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink GPU culling counts"),
            size: 4 * culling.batch_count().max(1) as u64,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink GPU culling view"),
            size: std::mem::size_of::<CullingView>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let clusters =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink GPU culling clusters"),
                contents: bytemuck::cast_slice(&vec![
                    GpuCluster::default();
                    count
                ]),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST,
            });
        let draws = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink GPU culling draws"),
            size: u64::from(cluster_count) * DRAW_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink GPU culling bindings"),
            layout: &pipeline.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: view.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: clusters.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: draws.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: count_buffer.as_entire_binding(),
                },
            ],
        });
        Some(Self {
            view,
            clusters,
            draws,
            counts: compact.then_some(count_buffer),
            bind_group,
            cluster_count,
            uploaded: None,
            staging: Vec::with_capacity(count),
        })
    }

    /// Uploads changed cluster bounds and the view, and records the culling
    /// pass that writes this frame's draws.
    pub(super) fn record(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        pipeline: &GpuCullingPipeline,
        culling: &SceneCulling,
    ) {
        let revision = culling.bounds_revision();
        if self.uploaded != Some(revision) {
            self.staging.clear();
            self.staging.extend(culling.cluster_boxes().map(
                |(cluster, [low, high])| GpuCluster {
                    min: [cluster.min[0], low, cluster.min[1]],
                    first_index: cluster.first_index,
                    max: [cluster.max[0], high, cluster.max[1]],
                    index_count: cluster.index_count,
                    batch: cluster.batch as u32,
                    batch_start:
                        culling.batch_cluster_range(cluster.batch).start as u32,
                    _padding: [0; 2],
                },
            ));
            queue.write_buffer(
                &self.clusters,
                0,
                bytemuck::cast_slice(&self.staging),
            );
            self.uploaded = Some(revision);
        }
        // Without a view, planes that every point passes keep everything.
        let planes = culling
            .frustum_planes()
            .unwrap_or([Vec4::new(0.0, 0.0, 0.0, 1.0); 5])
            .map(|plane| plane.to_array());
        queue.write_buffer(
            &self.view,
            0,
            bytemuck::bytes_of(&CullingView {
                planes,
                cluster_count: self.cluster_count,
                compact: u32::from(self.counts.is_some()),
                _padding: [0; 2],
            }),
        );
        if let Some(counts) = &self.counts {
            encoder.clear_buffer(counts, 0, None);
        }
        let mut pass =
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Redlink GPU culling pass"),
                timestamp_writes: None,
            });
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.dispatch_workgroups(
            self.cluster_count.div_ceil(WORKGROUP_SIZE),
            1,
            1,
        );
    }

    /// Draws `batch`, whose clusters are `clusters`, with their culled
    /// draws.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        batch: usize,
        clusters: Range<usize>,
    ) {
        let count = u32::try_from(clusters.len()).unwrap_or(u32::MAX);
        let offset = clusters.start as u64 * DRAW_BYTES;
        match &self.counts {
            Some(counts) => pass.multi_draw_indexed_indirect_count(
                &self.draws,
                offset,
                counts,
                batch as u64 * 4,
                count,
            ),
            None => {
                pass.multi_draw_indexed_indirect(&self.draws, offset, count);
            }
        }
    }
}

#[cfg(test)]
mod tests;
