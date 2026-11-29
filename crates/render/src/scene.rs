use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh};
use wgpu::util::DeviceExt;

use crate::{RenderError, SceneBatch, SceneMaterial, SceneVertex};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    position: [f32; 3],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
}

pub(super) struct UploadedScene {
    pub(super) vertex_buffer: wgpu::Buffer,
    pub(super) index_buffer: wgpu::Buffer,
    pub(super) materials: Vec<UploadedMaterial>,
    pub(super) batches: Vec<SceneBatch>,
    camera_buffer: wgpu::Buffer,
    pub(super) camera_bind_group: wgpu::BindGroup,
}

pub(super) struct UploadedMaterial {
    _texture: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
}

impl UploadedScene {
    #[allow(
        clippy::too_many_arguments,
        reason = "GPU upload requires device state plus four parallel scene slices"
    )]
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_layout: &wgpu::BindGroupLayout,
        material_layout: &wgpu::BindGroupLayout,
        vertices: &[SceneVertex],
        indices: &[u32],
        materials: &[SceneMaterial<'_>],
        batches: &[SceneBatch],
    ) -> Result<Self, RenderError> {
        if vertices.is_empty()
            || indices.is_empty()
            || !indices.len().is_multiple_of(3)
            || materials.is_empty()
            || batches.is_empty()
        {
            return Err(RenderError::EmptyScene);
        }
        if let Some(index) = indices.iter().copied().find(|index| {
            usize::try_from(*index)
                .map_or(true, |index| index >= vertices.len())
        }) {
            return Err(RenderError::InvalidSceneIndex {
                index,
                vertices: vertices.len(),
            });
        }
        let vertices: Vec<_> = vertices
            .iter()
            .map(|vertex| GpuVertex {
                position: vertex.position,
                uv: vertex.uv,
            })
            .collect();
        let vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene indices"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let camera_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene camera"),
                contents: bytemuck::bytes_of(&CameraUniform {
                    view_projection: Mat4::IDENTITY.to_cols_array_2d(),
                }),
                usage: wgpu::BufferUsages::UNIFORM
                    | wgpu::BufferUsages::COPY_DST,
            });
        let camera_bind_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Redlink scene camera bindings"),
                layout: camera_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                }],
            });
        let materials = materials
            .iter()
            .map(|material| {
                upload_material(device, queue, material_layout, material)
            })
            .collect::<Result<Vec<_>, _>>()?;
        validate_batches(indices.len(), materials.len(), batches)?;
        Ok(Self {
            vertex_buffer,
            index_buffer,
            materials,
            batches: batches.to_vec(),
            camera_buffer,
            camera_bind_group,
        })
    }

    pub(super) fn update_camera(
        &self,
        queue: &wgpu::Queue,
        position: [f32; 3],
        forward: [f32; 3],
        width: u32,
        height: u32,
    ) -> Result<(), RenderError> {
        let position = Vec3::from_array(position);
        let forward = Vec3::from_array(forward);
        if !position.is_finite()
            || !forward.is_finite()
            || forward.length_squared() == 0.0
        {
            return Err(RenderError::InvalidCamera);
        }
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let projection = rh::proj::directx::perspective(
            75.0_f32.to_radians(),
            aspect,
            1.0,
            32_768.0,
        );
        let view =
            rh::view::look_to_mat4(position, forward.normalize(), Vec3::Y);
        let uniform = CameraUniform {
            view_projection: (projection * view).to_cols_array_2d(),
        };
        queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::bytes_of(&uniform),
        );
        Ok(())
    }
}

fn upload_material(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    material: &SceneMaterial<'_>,
) -> Result<UploadedMaterial, RenderError> {
    crate::image::validate_image_data(
        material.width,
        material.height,
        material.pixels.len(),
    )?;
    let maximum = device.limits().max_texture_dimension_2d;
    if material.width > maximum || material.height > maximum {
        return Err(RenderError::ImageExceedsDeviceLimit {
            width: material.width,
            height: material.height,
            maximum,
        });
    }
    let size = wgpu::Extent3d {
        width: material.width,
        height: material.height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Redlink wall material"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        material.pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(material.width * 4),
            rows_per_image: Some(material.height),
        },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Redlink wall material sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Redlink wall material bindings"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    Ok(UploadedMaterial { _texture: texture, bind_group })
}

fn validate_batches(
    index_len: usize,
    material_len: usize,
    batches: &[SceneBatch],
) -> Result<(), RenderError> {
    for batch in batches {
        let end = batch
            .first_index
            .checked_add(batch.index_count)
            .ok_or(RenderError::InvalidSceneBatch)?;
        if batch.index_count == 0
            || !batch.index_count.is_multiple_of(3)
            || usize::try_from(end).map_or(true, |end| end > index_len)
            || batch.material >= material_len
        {
            return Err(RenderError::InvalidSceneBatch);
        }
    }
    Ok(())
}

pub(super) fn create_camera_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Redlink scene camera layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

pub(super) fn create_material_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Redlink wall material layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float {
                        filterable: true,
                    },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(
                    wgpu::SamplerBindingType::Filtering,
                ),
                count: None,
            },
        ],
    })
}

pub(super) fn create_scene_pipeline(
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    material_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink scene pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(material_layout)],
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink wall scene pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 12,
                        shader_location: 1,
                    },
                ],
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) struct DepthTarget {
    _texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
}

pub(super) fn create_depth_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> DepthTarget {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Redlink scene depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    DepthTarget { _texture: texture, view }
}

#[cfg(test)]
mod tests;
