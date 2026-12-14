//! Shorthand for the GPU objects that several passes create alike.

use std::num::TryFromIntError;

use wgpu::util::DeviceExt;

use crate::RenderError;

/// A whole buffer, read as `ty`.
pub(crate) const fn buffer_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BufferBindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) const fn uniform_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    buffer_entry(binding, visibility, wgpu::BufferBindingType::Uniform)
}

/// A 2D texture that the fragment stage reads texel by texel.
pub(crate) const fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    float_texture_entry(binding, false)
}

/// A 2D texture that the fragment stage may sample with a filter.
pub(crate) const fn filterable_texture_entry(
    binding: u32,
) -> wgpu::BindGroupLayoutEntry {
    float_texture_entry(binding, true)
}

const fn float_texture_entry(
    binding: u32,
    filterable: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) const fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

/// A uniform buffer of `size` bytes, written each time its values change.
pub(crate) fn uniform_buffer(
    device: &wgpu::Device,
    label: &str,
    size: usize,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A buffer that starts out holding `contents`.
pub(crate) fn filled_buffer(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents,
        usage,
    })
}

/// A 2D texture without mipmaps.
pub(crate) const fn texture_descriptor(
    label: &str,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureDescriptor<'_> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    }
}

/// A texture that shaders read, filled with tightly packed `texels`.
pub(crate) fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    texels: &[u8],
) -> wgpu::Texture {
    device.create_texture_with_data(
        queue,
        &texture_descriptor(
            label,
            size,
            format,
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
        ),
        wgpu::util::TextureDataOrder::LayerMajor,
        texels,
    )
}

/// Fails when a texture of this size exceeds what the device supports.
pub(crate) fn check_texture_size(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> Result<(), RenderError> {
    let maximum = device.limits().max_texture_dimension_2d;
    if width > maximum || height > maximum {
        return Err(RenderError::ImageExceedsDeviceLimit {
            width,
            height,
            maximum,
        });
    }
    Ok(())
}

/// A pipeline that runs `fragment` for every pixel of the target. It draws
/// three vertices.
pub(crate) fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    fragment: wgpu::ShaderModuleDescriptor<'_>,
    bind_group_layouts: &[Option<&wgpu::BindGroupLayout>],
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let vertex =
        device.create_shader_module(wgpu::include_wgsl!("fullscreen.wgsl"));
    let fragment = device.create_shader_module(fragment);
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts,
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &vertex,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &fragment,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Draws to `view` with `load`, and keeps the result.
pub(crate) const fn color_attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
    }
}

/// Tests against the depth in `view` with `load`, and keeps the result.
pub(crate) const fn depth_attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<f32>,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }),
        stencil_ops: None,
    }
}

/// A vertex buffer with one instance per drawn thing, which grows when more
/// are written than it holds.
pub(crate) struct InstanceBuffer {
    label: &'static str,
    buffer: Option<wgpu::Buffer>,
    count: u32,
}

impl InstanceBuffer {
    pub(crate) const fn new(label: &'static str) -> Self {
        Self { label, buffer: None, count: 0 }
    }

    /// The instances to draw; the buffer may hold older ones after them.
    pub(crate) const fn count(&self) -> u32 {
        self.count
    }

    /// The buffer, once anything has been written.
    pub(crate) const fn buffer(&self) -> Option<&wgpu::Buffer> {
        self.buffer.as_ref()
    }

    /// Leaves nothing to draw but keeps the buffer.
    pub(crate) const fn empty(&mut self) {
        self.count = 0;
    }

    /// Replaces the instances. Fails when there are more than a draw can
    /// count.
    pub(crate) fn write<T: bytemuck::Pod>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        instances: &[T],
    ) -> Result<(), TryFromIntError> {
        self.count = u32::try_from(instances.len())?;
        if instances.is_empty() {
            return Ok(());
        }
        let bytes: &[u8] = bytemuck::cast_slice(instances);
        let buffer = match &mut self.buffer {
            Some(buffer) if bytes.len() as u64 <= buffer.size() => buffer,
            slot => {
                let capacity = instances.len().next_power_of_two();
                slot.insert(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(self.label),
                    size: (capacity * std::mem::size_of::<T>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX
                        | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }))
            }
        };
        queue.write_buffer(buffer, 0, bytes);
        Ok(())
    }
}
