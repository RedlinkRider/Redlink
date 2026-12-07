//! Farthest-depth mip chain of the scene depth, for occlusion tests.

use super::pipeline::DepthTarget;

const WORKGROUP_SIZE: u32 = 8;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

pub(super) const SHADER: &str = include_str!("hierarchical_depth.wgsl");

/// Size of the first hierarchical depth level for a depth target of `width` by
/// `height`, and its level count.
pub(super) fn hierarchical_extent(width: u32, height: u32) -> ([u32; 2], u32) {
    let size = [width.div_ceil(2).max(1), height.div_ceil(2).max(1)];
    (size, size[0].max(size[1]).ilog2() + 1)
}

/// The reduction pipelines, created once per device.
pub(crate) struct HierarchicalDepthPipeline {
    from_depth: wgpu::ComputePipeline,
    from_level: wgpu::ComputePipeline,
}

impl HierarchicalDepthPipeline {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader =
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Redlink hierarchical depth shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        let pipeline = |entry_point| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Redlink hierarchical depth pipeline"),
                layout: None,
                module: &shader,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(
                ),
                cache: None,
            })
        };
        Self {
            from_depth: pipeline("from_depth"),
            from_level: pipeline("from_level"),
        }
    }
}

/// Hierarchical depth of one depth target.
pub(crate) struct HierarchicalDepth {
    /// Every level, for occlusion tests.
    pub(super) view: wgpu::TextureView,
    /// Reduction steps, finest level first.
    levels: Vec<(wgpu::BindGroup, [u32; 2])>,
    /// Changes whenever it is created, so users rebind it.
    pub(super) generation: u64,
}

impl HierarchicalDepth {
    pub(crate) fn new(
        device: &wgpu::Device,
        pipeline: &HierarchicalDepthPipeline,
        depth: &DepthTarget,
        generation: u64,
    ) -> Self {
        let ([width, height], level_count) =
            hierarchical_extent(depth.size[0], depth.size[1]);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Redlink hierarchical depth"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let level_view = |level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..wgpu::TextureViewDescriptor::default()
            })
        };
        let levels = (0..level_count)
            .map(|level| {
                let size = [(width >> level).max(1), (height >> level).max(1)];
                let target = level_view(level);
                let source = (level > 0).then(|| level_view(level - 1));
                let (compute, binding, resource) = match &source {
                    None => (&pipeline.from_depth, 0, &depth.view),
                    Some(view) => (&pipeline.from_level, 1, view),
                };
                let bind_group =
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Redlink hierarchical depth level"),
                        layout: &compute.get_bind_group_layout(0),
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding,
                                resource: wgpu::BindingResource::TextureView(
                                    resource,
                                ),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::TextureView(
                                    &target,
                                ),
                            },
                        ],
                    });
                (bind_group, size)
            })
            .collect();
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            levels,
            generation,
        }
    }

    pub(crate) fn level_count(&self) -> u32 {
        self.levels.len() as u32
    }

    /// Records the reduction of the depth target into every level.
    pub(crate) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &HierarchicalDepthPipeline,
    ) {
        let mut pass =
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Redlink hierarchical depth pass"),
                timestamp_writes: None,
            });
        for (level, (bind_group, [width, height])) in
            self.levels.iter().enumerate()
        {
            pass.set_pipeline(if level == 0 {
                &pipeline.from_depth
            } else {
                &pipeline.from_level
            });
            pass.set_bind_group(0, bind_group, &[]);
            pass.dispatch_workgroups(
                width.div_ceil(WORKGROUP_SIZE),
                height.div_ceil(WORKGROUP_SIZE),
                1,
            );
        }
    }
}

#[cfg(test)]
mod tests;
