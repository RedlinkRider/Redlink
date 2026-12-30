//! Shows one image across the surface, and checks the texel data of images and
//! palettes.

use crate::gpu;
use crate::view::PixelRect;
use crate::{RenderError, SurfaceSize};

pub(super) struct UploadedImage {
    pub(super) _texture: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl UploadedImage {
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<Self, RenderError> {
        validate_image_data(width, height, pixels.len())?;
        gpu::check_texture_size(device, width, height)?;
        let texture = gpu::upload_texture(
            device,
            queue,
            "Redlink presented image",
            [width, height],
            wgpu::TextureFormat::Rgba8UnormSrgb,
            pixels,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Redlink presented image sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink presented image bindings"),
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
        Ok(Self { _texture: texture, bind_group, width, height })
    }

    /// Draws the image aspect-fitted and centred on a surface of `surface`
    /// size; nothing when no viewport fits.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        surface: SurfaceSize,
    ) {
        let viewport = aspect_fit_viewport(
            surface,
            SurfaceSize::new(self.width, self.height),
        );
        if let Some(viewport) = viewport {
            viewport.set_viewport(pass);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}

pub(super) fn create_bind_group_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Redlink image bind group layout"),
        entries: &[gpu::filterable_texture_entry(0), gpu::sampler_entry(1)],
    })
}

pub(super) fn create_pipeline(
    device: &wgpu::Device,
    bind_group_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("image.wgsl"));
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink image pipeline layout"),
            bind_group_layouts: &[Some(bind_group_layout)],
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink image pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn aspect_fit_viewport(
    surface: SurfaceSize,
    image: SurfaceSize,
) -> Option<PixelRect> {
    if !surface.is_renderable() || !image.is_renderable() {
        return None;
    }

    let surface_width = u64::from(surface.width);
    let surface_height = u64::from(surface.height);
    let image_width = u64::from(image.width);
    let image_height = u64::from(image.height);
    let (width, height) =
        if surface_width * image_height > surface_height * image_width {
            (surface_height * image_width / image_height, surface_height)
        } else {
            (surface_width, surface_width * image_height / image_width)
        };
    let width = u32::try_from(width).ok()?;
    let height = u32::try_from(height).ok()?;
    Some(PixelRect {
        x: (surface.width - width) / 2,
        y: (surface.height - height) / 2,
        width,
        height,
    })
}

pub(super) fn validate_image_data(
    width: u32,
    height: u32,
    actual: usize,
) -> Result<(), RenderError> {
    validate_texel_data(width, height, 4, actual)
}

/// Checks that `actual` bytes hold `width * height` tightly packed texels
/// of `texel_bytes` bytes each.
pub(super) fn validate_texel_data(
    width: u32,
    height: u32,
    texel_bytes: usize,
    actual: usize,
) -> Result<(), RenderError> {
    if width == 0 || height == 0 {
        return Err(RenderError::EmptyImage);
    }
    let expected = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(texel_bytes))
        .ok_or(RenderError::ImageTooLarge { width, height })?;
    if actual != expected {
        return Err(RenderError::InvalidImageData {
            width,
            height,
            expected,
            actual,
        });
    }
    Ok(())
}

/// Rewrites the rows of an RGBA8 palette texture in place, as when the view
/// switches to another PLAYPAL palette. Rows that only one of both has stay,
/// as maps bring colormaps of their own.
pub(super) fn rewrite_palette_rows(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    pixels: &[u8],
) -> Result<(), RenderError> {
    let mut size = texture.size();
    let row = size.width as usize * 4;
    if pixels.is_empty() || !pixels.len().is_multiple_of(row) {
        return Err(RenderError::InvalidScreenPalette);
    }
    let rows = u32::try_from(pixels.len() / row).unwrap_or(u32::MAX);
    size.height = size.height.min(rows);
    queue.write_texture(
        texture.as_image_copy(),
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * 4),
            rows_per_image: Some(size.height),
        },
        size,
    );
    Ok(())
}

/// Gamma correction levels, from off. Source: `usegamma`.
pub const GAMMA_LEVELS: u8 = 5;

/// The power that gamma `level` raises each colour to.
pub(super) fn gamma_exponent(level: u8) -> f32 {
    1.0 / (1.0 + f32::from(level.min(GAMMA_LEVELS - 1)) / 4.0)
}

/// RGBA8 palette colours brightened by gamma `level`: raised to the power
/// `1 / (1 + level / 4)`. The curves are
/// Redlink's own, rising like the original's five levels.
pub(super) fn gamma_corrected(
    pixels: &[u8],
    level: u8,
) -> std::borrow::Cow<'_, [u8]> {
    if level == 0 {
        return std::borrow::Cow::Borrowed(pixels);
    }
    let exponent = gamma_exponent(level);
    let curve: Vec<u8> = (0..=u8::MAX)
        .map(|value| {
            (255.0 * (f32::from(value) / 255.0).powf(exponent)).round() as u8
        })
        .collect();
    pixels
        .iter()
        .enumerate()
        .map(|(index, value)| {
            if index % 4 == 3 {
                *value
            } else {
                curve.get(usize::from(*value)).copied().unwrap_or(*value)
            }
        })
        .collect::<Vec<_>>()
        .into()
}
