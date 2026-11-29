use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh};
use wgpu::util::DeviceExt;

use crate::RenderError;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    position: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
}

pub(super) struct UploadedScene {
    pub(super) vertex_buffer: wgpu::Buffer,
    pub(super) index_buffer: wgpu::Buffer,
    pub(super) index_count: u32,
    camera_buffer: wgpu::Buffer,
    pub(super) camera_bind_group: wgpu::BindGroup,
}

impl UploadedScene {
    pub(super) fn new(
        device: &wgpu::Device,
        camera_layout: &wgpu::BindGroupLayout,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) -> Result<Self, RenderError> {
        if positions.is_empty()
            || indices.is_empty()
            || !indices.len().is_multiple_of(3)
        {
            return Err(RenderError::EmptyScene);
        }
        if let Some(index) = indices.iter().copied().find(|index| {
            usize::try_from(*index)
                .map_or(true, |index| index >= positions.len())
        }) {
            return Err(RenderError::InvalidSceneIndex {
                index,
                vertices: positions.len(),
            });
        }
        let index_count = u32::try_from(indices.len())
            .map_err(|_| RenderError::TooManySceneIndices)?;
        let vertices: Vec<_> = positions
            .iter()
            .copied()
            .map(|position| GpuVertex { position })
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
        Ok(Self {
            vertex_buffer,
            index_buffer,
            index_count,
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

pub(super) fn create_scene_pipeline(
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink scene pipeline layout"),
            bind_group_layouts: &[Some(camera_layout)],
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
                attributes: &[wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                }],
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
