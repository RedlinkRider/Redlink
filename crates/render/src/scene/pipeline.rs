//! The scene's pipelines, their layouts and the depth buffer.

use super::GpuVertex;
use super::material::MATERIAL_UNIFORM_SIZE;
use crate::backend::RendererBackend;
use crate::gpu;
use crate::visibility::ID_FORMAT;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

pub(crate) fn create_camera_layout(
    device: &wgpu::Device,
    backend: RendererBackend,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Redlink scene camera layout"),
        entries: &[
            // The fragment stage reads the sky scale.
            gpu::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
            gpu::buffer_entry(
                1,
                wgpu::ShaderStages::VERTEX,
                scene_table_binding(backend),
            ),
            gpu::buffer_entry(
                2,
                wgpu::ShaderStages::VERTEX,
                scene_table_binding(backend),
            ),
            gpu::filterable_texture_entry(3),
            gpu::buffer_entry(
                4,
                wgpu::ShaderStages::VERTEX,
                scene_table_binding(backend),
            ),
            gpu::texture_entry(5),
        ],
    })
}

const fn scene_table_binding(
    backend: RendererBackend,
) -> wgpu::BufferBindingType {
    if backend.uses_uniform_scene_tables() {
        wgpu::BufferBindingType::Uniform
    } else {
        wgpu::BufferBindingType::Storage { read_only: true }
    }
}

pub(crate) fn create_material_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Redlink wall material layout"),
        entries: &[
            gpu::filterable_texture_entry(0),
            gpu::sampler_entry(1),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        MATERIAL_UNIFORM_SIZE,
                    ),
                },
                count: None,
            },
            gpu::filterable_texture_entry(3),
            gpu::filterable_texture_entry(4),
        ],
    })
}

/// Scene pipelines for one colour target set: opaque materials draw
/// without discarding, so hidden fragments are rejected before shading.
pub(crate) struct ScenePipelines {
    pub(crate) opaque: wgpu::RenderPipeline,
    pub(crate) masked: wgpu::RenderPipeline,
    /// Blends translucent materials over the finished scene by their shares,
    /// without writing depth or surface IDs: what lies
    /// behind them stays in sight.
    pub(crate) blended: wgpu::RenderPipeline,
    /// Depth-tests scene geometry against the finished depth buffer
    /// without writing, for the occlusion probe; only on the variant
    /// without surface IDs.
    pub(crate) depth_test: Option<wgpu::RenderPipeline>,
}

/// Attributes of [`GpuVertex`], shared by every scene pipeline.
const SCENE_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 7] = [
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
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32x4,
        offset: 20,
        shader_location: 2,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: 36,
        shader_location: 3,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32x2,
        offset: 44,
        shader_location: 4,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32,
        offset: 52,
        shader_location: 5,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32x2,
        offset: 56,
        shader_location: 6,
    },
];

fn scene_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &SCENE_VERTEX_ATTRIBUTES,
    }
}

/// The scene's pipelines, and those that also write surface IDs on a backend
/// that can report visible surfaces.
pub(crate) fn create_scene_pipelines(
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    material_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
    backend: RendererBackend,
) -> (ScenePipelines, Option<ScenePipelines>) {
    let create = |surface_ids| {
        create_pipelines(
            device,
            camera_layout,
            material_layout,
            surface_format,
            surface_ids,
            backend,
        )
    };
    (create(false), backend.supports_visibility().then(|| create(true)))
}

fn create_pipelines(
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    material_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
    surface_ids: bool,
    backend: RendererBackend,
) -> ScenePipelines {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Redlink wall scene shader"),
        source: wgpu::ShaderSource::Wgsl(backend.scene_shader()),
    });
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink scene pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(material_layout)],
            immediate_size: 0,
        });
    let pipeline = |fragment, blended| {
        create_scene_pipeline(
            device,
            &shader,
            &layout,
            surface_format,
            surface_ids,
            (fragment, blended),
        )
    };
    let (opaque, masked) = if surface_ids {
        ("fragment_with_surface", "fragment_masked_with_surface")
    } else {
        ("fragment_main", "fragment_masked")
    };
    let depth_test = (!surface_ids)
        .then(|| create_depth_test_pipeline(device, &shader, camera_layout));
    ScenePipelines {
        opaque: pipeline(opaque, false),
        masked: pipeline(masked, false),
        blended: pipeline("fragment_translucent", true),
        depth_test,
    }
}

/// Draws scene geometry depth-only, passing fragments that are not behind
/// the stored depth, without writing it. The vertex stage is the scene's,
/// whose invariant position reproduces the stored depth exactly.
fn create_depth_test_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    camera_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink scene depth test layout"),
            bind_group_layouts: &[Some(camera_layout)],
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink scene depth test pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(scene_vertex_layout())],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

/// A scene pipeline with the given fragment entry point and whether it blends
/// over what is drawn.
fn create_scene_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    surface_format: wgpu::TextureFormat,
    surface_ids: bool,
    (fragment_entry, blended): (&str, bool),
) -> wgpu::RenderPipeline {
    let color = Some(wgpu::ColorTargetState {
        format: surface_format,
        blend: blended
            .then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    });
    let with_ids = [
        color.clone(),
        Some(wgpu::ColorTargetState {
            format: ID_FORMAT,
            blend: None,
            write_mask: if blended {
                wgpu::ColorWrites::empty()
            } else {
                wgpu::ColorWrites::ALL
            },
        }),
    ];
    let targets: &[Option<wgpu::ColorTargetState>] =
        if surface_ids { &with_ids } else { std::slice::from_ref(&color) };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink wall scene pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(scene_vertex_layout())],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!blended),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(crate) struct DepthTarget {
    _texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
}

pub(crate) fn create_depth_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> DepthTarget {
    let texture = device.create_texture(&gpu::texture_descriptor(
        "Redlink scene depth",
        [width.max(1), height.max(1)],
        DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    ));
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    DepthTarget { _texture: texture, view }
}
