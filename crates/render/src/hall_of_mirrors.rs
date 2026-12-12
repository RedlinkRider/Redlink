//! The hall of mirrors: a pixel of the world view that nothing covers keeps
//! what the frames before left there. The world is drawn into a texture that
//! lasts between frames and then copied to each frame, since a presented
//! surface is not preserved.

/// The world view kept between frames while the hall of mirrors is on.
pub(super) struct HallOfMirrors {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    enabled: bool,
    kept: Option<KeptView>,
}

struct KeptView {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    /// Whether it holds an earlier frame of the same world view.
    drawn: bool,
}

/// Where the world is drawn while the hall of mirrors is on.
pub(super) struct ViewTarget {
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    /// Whether an earlier frame is there to draw over.
    pub(super) drawn: bool,
}

impl HallOfMirrors {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink hall of mirrors layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float {
                            filterable: false,
                        },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }],
            });
        Self {
            pipeline: create_pipeline(device, &layout, format),
            layout,
            enabled: false,
            kept: None,
        }
    }

    pub(super) fn set_format(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) {
        self.pipeline = create_pipeline(device, &self.layout, format);
        self.kept = None;
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.kept = None;
        }
    }

    /// Starts the next world view from a cleared one, so it never shows
    /// another screen.
    pub(super) const fn forget(&mut self) {
        if let Some(kept) = &mut self.kept {
            kept.drawn = false;
        }
    }

    /// The target for the next world view of `size` pixels, or `None` while
    /// the hall of mirrors is off.
    pub(super) fn target(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
    ) -> Option<ViewTarget> {
        if !self.enabled {
            return None;
        }
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        if self.kept.as_ref().is_some_and(|kept| kept.texture.size() != size) {
            self.kept = None;
        }
        let kept = self.kept.get_or_insert_with(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Redlink kept world view"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view =
                texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group =
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Redlink hall of mirrors bindings"),
                    layout: &self.layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    }],
                });
            KeptView { texture, bind_group, drawn: false }
        });
        Some(ViewTarget {
            texture: kept.texture.clone(),
            view: kept
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default()),
            drawn: std::mem::replace(&mut kept.drawn, true),
        })
    }

    /// Copies the kept world view to the whole of `frame`.
    pub(super) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::TextureView,
    ) {
        let Some(kept) = &self.kept else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Redlink hall of mirrors pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: frame,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &kept.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device
        .create_shader_module(wgpu::include_wgsl!("hall_of_mirrors.wgsl"));
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink hall of mirrors pipeline layout"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink hall of mirrors pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
