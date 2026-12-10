//! The screen melt between game screens: the old screen is captured once,
//! then drawn over each new frame with every column shifted down by its own
//! distance. Source: `wipe_doMelt`.

use bytemuck::{Pod, Zeroable};

/// Classic screen rows the surface height spans.
const CLASSIC_ROWS: f32 = 200.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeltUniform {
    /// Device pixels per classic row, device pixels per column, the column
    /// count, then padding.
    parameters: [f32; 4],
}

/// The captured screen and the column distances it melts by.
pub(super) struct Wipe {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    start: Option<wgpu::Texture>,
    /// The column distances, in classic rows, and the bindings that read
    /// them with the start screen.
    columns: Option<(wgpu::Texture, wgpu::BindGroup)>,
}

impl Wipe {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float {
                    filterable: false,
                },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink wipe layout"),
                entries: &[
                    texture_entry(0),
                    texture_entry(1),
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink wipe parameters"),
            size: std::mem::size_of::<MeltUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline: create_pipeline(device, &layout, format),
            layout,
            uniform,
            start: None,
            columns: None,
        }
    }

    /// Follows a new surface format; a screen captured in the old one is
    /// dropped.
    pub(super) fn set_format(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) {
        self.pipeline = create_pipeline(device, &self.layout, format);
        self.end();
    }

    /// A texture to draw the screen into that the melt starts from.
    pub(super) fn start_target(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Redlink wipe start screen"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// Keeps `start` as the screen the next melt shows.
    pub(super) fn set_start(&mut self, start: wgpu::Texture) {
        self.start = Some(start);
        self.columns = None;
    }

    pub(super) const fn has_start(&self) -> bool {
        self.start.is_some()
    }

    /// Drops the captured screen.
    pub(super) fn end(&mut self) {
        self.start = None;
        self.columns = None;
    }

    /// Sets how far each column has melted, in classic rows from the top,
    /// for a surface `size` in device pixels.
    pub(super) fn set_columns(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        distances: &[f32],
        size: (u32, u32),
    ) {
        let Some(start) = &self.start else {
            return;
        };
        let Ok(count) = u32::try_from(distances.len()) else {
            return;
        };
        if count == 0 {
            return;
        }
        if self
            .columns
            .as_ref()
            .is_some_and(|(columns, _)| columns.width() != count)
        {
            self.columns = None;
        }
        let (columns, _) = self.columns.get_or_insert_with(|| {
            let columns = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Redlink wipe columns"),
                size: wgpu::Extent3d {
                    width: count,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let start_view =
                start.create_view(&wgpu::TextureViewDescriptor::default());
            let columns_view =
                columns.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group =
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Redlink wipe bindings"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(
                                &start_view,
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(
                                &columns_view,
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.uniform.as_entire_binding(),
                        },
                    ],
                });
            (columns, bind_group)
        });
        queue.write_texture(
            columns.as_image_copy(),
            bytemuck::cast_slice(distances),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(count * 4),
                rows_per_image: None,
            },
            columns.size(),
        );
        let (width, height) = size;
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&MeltUniform {
                parameters: [
                    height as f32 / CLASSIC_ROWS,
                    width as f32 / count as f32,
                    count as f32,
                    0.0,
                ],
            }),
        );
    }

    /// Draws the melting start screen over `view`.
    pub(super) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
    ) {
        let Some((_, bind_group)) = &self.columns else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Redlink wipe pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("wipe.wgsl"));
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink wipe pipeline layout"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink wipe pipeline"),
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
