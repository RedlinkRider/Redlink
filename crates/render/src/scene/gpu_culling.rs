//! View culling of scene clusters on the GPU.
//!
//! Each frame a compute pass tests every cluster's bounds against the view
//! frustum and writes indexed indirect draws. The scene pass then draws each
//! batch's clusters with one multi-draw call, so CPU work no longer depends
//! on how many clusters a batch has. Where the device can take the draw
//! count from a buffer, the pass packs each batch's visible draws together
//! and counts them; otherwise each cluster keeps a draw, empty when out of
//! view.
//!
//! With occlusion, the scene is drawn in two phases. The first draws the
//! clusters visible last frame; their depth is reduced to hierarchical depth, and the
//! second phase tests every cluster in view against it, drawing those that
//! are visible and were not drawn yet.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};
use wgpu::util::DeviceExt;

use super::culling::SceneCulling;
use super::hierarchical_depth::HierarchicalDepth;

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

/// The scene draws of one occlusion phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CullingPhase {
    /// Clusters visible last frame, or every visible cluster without
    /// occlusion.
    First,
    /// Clusters found visible after the first phase's depth.
    Second,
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
    levels: u32,
    _padding: u32,
    view_projection: [[f32; 4]; 4],
    viewport: [f32; 4],
}

/// The culling compute pipelines, created once per device.
pub(crate) struct GpuCullingPipeline {
    layout: wgpu::BindGroupLayout,
    occlusion_layout: wgpu::BindGroupLayout,
    frustum: wgpu::ComputePipeline,
    first: wgpu::ComputePipeline,
    second: wgpu::ComputePipeline,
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
        let occlusion_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink GPU occlusion bindings"),
                entries: &[
                    storage(0, false),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float {
                                filterable: false,
                            },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });
        let shader =
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Redlink GPU culling shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        let pipeline = |layouts: &[Option<&wgpu::BindGroupLayout>],
                        entry_point| {
            let layout = device.create_pipeline_layout(
                &wgpu::PipelineLayoutDescriptor {
                    label: Some("Redlink GPU culling layout"),
                    bind_group_layouts: layouts,
                    immediate_size: 0,
                },
            );
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Redlink GPU culling pipeline"),
                layout: Some(&layout),
                module: &shader,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                cache: None,
            })
        };
        let frustum = pipeline(&[Some(&layout)], "cull");
        let both = [Some(&layout), Some(&occlusion_layout)];
        let first = pipeline(&both, "cull_first");
        let second = pipeline(&both, "cull_second");
        Self { layout, occlusion_layout, frustum, first, second }
    }
}

pub(super) const SHADER: &str = include_str!("gpu_culling.wgsl");

/// Draws written by one culling dispatch.
struct DrawTarget {
    draws: wgpu::Buffer,
    /// Visible draws per batch; present when compacting.
    counts: Option<wgpu::Buffer>,
    bind_group: wgpu::BindGroup,
}

impl DrawTarget {
    fn new(
        device: &wgpu::Device,
        pipeline: &GpuCullingPipeline,
        [view, clusters]: [&wgpu::Buffer; 2],
        [cluster_count, batch_count]: [u64; 2],
        compact: bool,
    ) -> Self {
        let draws = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink GPU culling draws"),
            size: cluster_count * DRAW_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
            mapped_at_creation: false,
        });
        let counts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink GPU culling counts"),
            size: 4 * batch_count.max(1),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_DST,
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
                    resource: counts.as_entire_binding(),
                },
            ],
        });
        Self { draws, counts: compact.then_some(counts), bind_group }
    }

    fn dispatch(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::ComputePipeline,
        occlusion: Option<&wgpu::BindGroup>,
        cluster_count: u32,
    ) {
        if let Some(counts) = &self.counts {
            encoder.clear_buffer(counts, 0, None);
        }
        let mut pass =
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Redlink GPU culling pass"),
                timestamp_writes: None,
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        if let Some(occlusion) = occlusion {
            pass.set_bind_group(1, occlusion, &[]);
        }
        pass.dispatch_workgroups(cluster_count.div_ceil(WORKGROUP_SIZE), 1, 1);
    }
}

/// Per-scene state of occlusion culling.
struct Occlusion {
    visible: wgpu::Buffer,
    second: DrawTarget,
    /// Bindings of the hierarchical depth with this generation.
    bindings: Option<(u64, wgpu::BindGroup)>,
}

impl Occlusion {
    /// Bindings of the visibility buffer and `hierarchy`.
    fn bind(
        &mut self,
        device: &wgpu::Device,
        pipeline: &GpuCullingPipeline,
        hierarchy: &HierarchicalDepth,
    ) -> &wgpu::BindGroup {
        if self
            .bindings
            .as_ref()
            .is_some_and(|(generation, _)| *generation != hierarchy.generation)
        {
            self.bindings = None;
        }
        let visible = &self.visible;
        &self
            .bindings
            .get_or_insert_with(|| {
                let bind_group =
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Redlink GPU occlusion bindings"),
                        layout: &pipeline.occlusion_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: visible.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(
                                    &hierarchy.view,
                                ),
                            },
                        ],
                    });
                (hierarchy.generation, bind_group)
            })
            .1
    }
}

/// Per-scene buffers of GPU culling.
pub(super) struct GpuCulling {
    view: wgpu::Buffer,
    clusters: wgpu::Buffer,
    first: DrawTarget,
    occlusion: Option<Occlusion>,
    /// Whether the last recorded frame culls in two phases.
    phased: bool,
    cluster_count: u32,
    /// Bounds revision last uploaded.
    uploaded: Option<u64>,
    staging: Vec<GpuCluster>,
}

impl GpuCulling {
    /// Buffers for `culling`'s clusters, or `None` without clusters.
    /// Occlusion needs draw counts from a buffer, and is left off without
    /// them.
    pub(super) fn new(
        device: &wgpu::Device,
        pipeline: &GpuCullingPipeline,
        culling: &SceneCulling,
        occlusion: bool,
    ) -> Option<Self> {
        let count = culling.cluster_count();
        let cluster_count = u32::try_from(count).ok().filter(|n| *n > 0)?;
        let compact = device
            .features()
            .contains(wgpu::Features::MULTI_DRAW_INDIRECT_COUNT);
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
        let sizes = [count as u64, culling.batch_count() as u64];
        let target = |compact| {
            DrawTarget::new(
                device,
                pipeline,
                [&view, &clusters],
                sizes,
                compact,
            )
        };
        let first = target(compact);
        let occlusion = (occlusion && compact).then(|| Occlusion {
            // Everything counts as visible until first tested.
            visible: device.create_buffer_init(
                &wgpu::util::BufferInitDescriptor {
                    label: Some("Redlink GPU occlusion visibility"),
                    contents: bytemuck::cast_slice(&vec![1_u32; count]),
                    usage: wgpu::BufferUsages::STORAGE,
                },
            ),
            second: target(true),
            bindings: None,
        });
        Some(Self {
            view,
            clusters,
            first,
            occlusion,
            phased: false,
            cluster_count,
            uploaded: None,
            staging: Vec::with_capacity(count),
        })
    }

    /// Whether the frame recorded last is drawn in two occlusion phases.
    pub(super) const fn phased(&self) -> bool {
        self.phased
    }

    /// Uploads changed cluster bounds and the view, and records the culling
    /// pass that writes the first phase's draws. `hierarchy` is the
    /// hierarchical depth the second phase will test against, with the
    /// scene viewport in depth pixels.
    pub(super) fn record(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        pipeline: &GpuCullingPipeline,
        culling: &SceneCulling,
        hierarchy: Option<(&HierarchicalDepth, [f32; 4])>,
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
                compact: u32::from(self.first.counts.is_some()),
                levels: hierarchy
                    .map_or(1, |(hierarchy, _)| hierarchy.level_count()),
                _padding: 0,
                view_projection: culling
                    .view_projection()
                    .unwrap_or(Mat4::IDENTITY)
                    .to_cols_array_2d(),
                viewport: hierarchy.map_or([0.0; 4], |(_, viewport)| viewport),
            }),
        );
        let bindings = match (&mut self.occlusion, hierarchy) {
            (Some(occlusion), Some((hierarchy, _))) => {
                Some(occlusion.bind(device, pipeline, hierarchy))
            }
            _ => None,
        };
        self.phased = bindings.is_some();
        match bindings {
            Some(bindings) => self.first.dispatch(
                encoder,
                &pipeline.first,
                Some(bindings),
                self.cluster_count,
            ),
            None => self.first.dispatch(
                encoder,
                &pipeline.frustum,
                None,
                self.cluster_count,
            ),
        }
    }

    /// Records the second phase's culling pass, after `hierarchy` holds the
    /// first phase's depth.
    pub(super) fn record_second(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &GpuCullingPipeline,
    ) {
        if let Some(Occlusion { second, bindings: Some((_, bindings)), .. }) =
            &self.occlusion
            && self.phased
        {
            second.dispatch(
                encoder,
                &pipeline.second,
                Some(bindings),
                self.cluster_count,
            );
        }
    }

    /// Draws `batch`, whose clusters are `clusters`, with the culled draws
    /// of `phase`.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        batch: usize,
        clusters: Range<usize>,
        phase: CullingPhase,
    ) {
        let target = match (phase, &self.occlusion) {
            (CullingPhase::First, _) => &self.first,
            (CullingPhase::Second, Some(occlusion)) if self.phased => {
                &occlusion.second
            }
            (CullingPhase::Second, _) => return,
        };
        let count = u32::try_from(clusters.len()).unwrap_or(u32::MAX);
        let offset = clusters.start as u64 * DRAW_BYTES;
        match &target.counts {
            Some(counts) => pass.multi_draw_indexed_indirect_count(
                &target.draws,
                offset,
                counts,
                batch as u64 * 4,
                count,
            ),
            None => {
                pass.multi_draw_indexed_indirect(&target.draws, offset, count);
            }
        }
    }
}

#[cfg(test)]
mod tests;
