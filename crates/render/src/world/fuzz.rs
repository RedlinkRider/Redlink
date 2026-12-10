//! Fuzz: shadow sprites, such as the spectre's, drawn as a darkened and
//! shifted copy of the scene behind them. Source: `R_DrawFuzzColumn`.

use bytemuck::{Pod, Zeroable};

/// The darkening of the copy: colormap 6 of 32, as a factor of encoded
/// colour. Source: `colormaps[6*256]` in `R_DrawFuzzColumn`.
const FUZZ_SHADE: f32 = 26.0 / 32.0;
/// Classic screen rows the scene height spans, for the size of a fuzz cell.
const CLASSIC_ROWS: f32 = 200.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FuzzUniform {
    /// Device pixels per classic pixel, the darkening factor, the level tic
    /// that moves the pattern, then padding.
    parameters: [f32; 4],
}

/// The pipeline and the copy of the scene fuzz samples.
pub(super) struct Fuzz {
    layout: wgpu::BindGroupLayout,
    pub(super) pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    copy: Option<(wgpu::Texture, wgpu::BindGroup)>,
    shade: f32,
}

impl Fuzz {
    pub(super) fn new(
        device: &wgpu::Device,
        camera_layout: &wgpu::BindGroupLayout,
        material_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink fuzz layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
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
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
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
        let pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Redlink fuzz pipeline layout"),
                bind_group_layouts: &[
                    Some(camera_layout),
                    Some(material_layout),
                    Some(&layout),
                ],
                immediate_size: 0,
            });
        let shader =
            device.create_shader_module(wgpu::include_wgsl!("../world.wgsl"));
        let pipeline = super::create_fuzz_pipeline(
            device,
            &shader,
            &pipeline_layout,
            format,
        );
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink fuzz parameters"),
            size: std::mem::size_of::<FuzzUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // An sRGB target stores colours decoded, so the encoded factor is
        // applied through the transfer curve.
        let shade =
            if format.is_srgb() { FUZZ_SHADE.powf(2.2) } else { FUZZ_SHADE };
        Self { layout, pipeline, uniform, copy: None, shade }
    }

    /// Copies the frame drawn so far and binds the copy for fuzz to sample.
    pub(super) fn copy_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
        level_tics: u32,
    ) {
        let size = frame.size();
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&FuzzUniform {
                parameters: [
                    (size.height as f32 / CLASSIC_ROWS).max(1.0),
                    self.shade,
                    level_tics as f32,
                    0.0,
                ],
            }),
        );
        if self.copy.as_ref().is_some_and(|(copy, _)| copy.size() != size) {
            self.copy = None;
        }
        let (copy, _) = self.copy.get_or_insert_with(|| {
            let copy = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Redlink fuzz scene copy"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: frame.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view =
                copy.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group =
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Redlink fuzz bindings"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.uniform.as_entire_binding(),
                        },
                    ],
                });
            (copy, bind_group)
        });
        encoder.copy_texture_to_texture(
            frame.as_image_copy(),
            copy.as_image_copy(),
            size,
        );
    }

    /// The copy and parameters bound for the fuzz pipeline.
    pub(super) fn bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.copy.as_ref().map(|(_, bind_group)| bind_group)
    }
}
