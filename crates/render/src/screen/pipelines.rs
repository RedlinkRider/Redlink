//! The pipelines for screen sprites, the border and screen flashes.

use super::{BORDER_SHADER, GpuSprite, SCREEN_SHADER};
use crate::gpu;

pub(super) fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    sprite_pipeline(device, &[Some(layout)], format, "fragment_main")
}

/// Screen sprites drawn as fuzz over the scene copy bound with
/// `copy_layout`.
pub(super) fn create_fuzz_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    copy_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    sprite_pipeline(
        device,
        &[Some(layout), Some(copy_layout)],
        format,
        "fragment_fuzz",
    )
}

fn sprite_pipeline(
    device: &wgpu::Device,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    format: wgpu::TextureFormat,
    fragment: &str,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Redlink screen shader"),
        source: wgpu::ShaderSource::Wgsl(SCREEN_SHADER.into()),
    });
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink screen pipeline layout"),
            bind_group_layouts: layouts,
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink screen pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuSprite>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32x4, 3 => Uint32, 4 => Float32x2],
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(fragment),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn create_border_pipeline(
    device: &wgpu::Device,
    atlas_layout: &wgpu::BindGroupLayout,
    border_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    gpu::fullscreen_pipeline(
        device,
        "Redlink screen-border pipeline",
        wgpu::ShaderModuleDescriptor {
            label: Some("Redlink screen-border shader"),
            source: wgpu::ShaderSource::Wgsl(BORDER_SHADER.into()),
        },
        &[Some(atlas_layout), Some(border_layout)],
        format,
        None,
    )
}

pub(super) fn create_flash_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    gpu::fullscreen_pipeline(
        device,
        "Redlink screen-flash pipeline",
        wgpu::include_wgsl!("../screen_flash.wgsl"),
        &[Some(layout)],
        format,
        Some(wgpu::BlendState::ALPHA_BLENDING),
    )
}
