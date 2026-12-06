//! Paletted images on a viewport-sized logical screen.
//!
//! The logical height is normalized to 200 units and its width follows the
//! complete surface aspect ratio. Doom's 320x200 art therefore keeps its
//! classic 4:3 display shape at a 4:3 viewport, while wider viewports gain
//! additional horizontal layout space. Images are packed once into one atlas,
//! and every placed image is one instance of one draw.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::{
    PALETTE_SIZE, RenderError, ScreenFlash, ScreenImage, ScreenSprite,
};

/// Logical height used by screen layouts, independent of surface resolution.
const SCREEN_HEIGHT: f32 = 200.0;
/// Logical width at the reference height preserves classic 4:3 pixel shape.
const SCREEN_WIDTH_AT_HEIGHT: f32 = 240.0;
/// Width of atlas shelves when no image is wider.
const ATLAS_WIDTH: u32 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct GpuSprite {
    position: [f32; 2],
    scale: [f32; 2],
    rect: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct ScreenUniform {
    origin: [f32; 2],
    scale: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BorderUniform {
    viewport: [u32; 4],
    flat: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FlashUniform {
    color: [f32; 4],
}

pub(super) struct ScreenRenderer {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    border_layout: wgpu::BindGroupLayout,
    border_pipeline: wgpu::RenderPipeline,
    border_buffer: wgpu::Buffer,
    border_bind_group: Option<wgpu::BindGroup>,
    border_rect: Option<[u32; 4]>,
    flash_layout: wgpu::BindGroupLayout,
    flash_pipeline: wgpu::RenderPipeline,
    flash_buffer: wgpu::Buffer,
    flash_bind_group: wgpu::BindGroup,
    flash_active: bool,
    uniform: wgpu::Buffer,
    atlas: Option<Atlas>,
    sprites: Option<wgpu::Buffer>,
    sprite_capacity: usize,
    sprite_count: u32,
}

struct Atlas {
    _texture: wgpu::Texture,
    _palette: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    rects: Vec<[u32; 4]>,
}

impl ScreenRenderer {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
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
                label: Some("Redlink screen layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    texture(1),
                    texture(2),
                ],
            });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink screen transform"),
            size: std::mem::size_of::<ScreenUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipeline = create_pipeline(device, &layout, format);
        let border_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink screen-border layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let border_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink screen-border transform"),
            size: std::mem::size_of::<BorderUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let border_pipeline =
            create_border_pipeline(device, &layout, &border_layout, format);
        let flash_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink screen-flash layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let flash_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink screen-flash colour"),
            size: std::mem::size_of::<FlashUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let flash_bind_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Redlink screen-flash bindings"),
                layout: &flash_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: flash_buffer.as_entire_binding(),
                }],
            });
        let flash_pipeline =
            create_flash_pipeline(device, &flash_layout, format);
        Self {
            layout,
            pipeline,
            border_layout,
            border_pipeline,
            border_buffer,
            border_bind_group: None,
            border_rect: None,
            flash_layout,
            flash_pipeline,
            flash_buffer,
            flash_bind_group,
            flash_active: false,
            uniform,
            atlas: None,
            sprites: None,
            sprite_capacity: 0,
            sprite_count: 0,
        }
    }

    pub(super) fn set_surface_format(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) {
        self.pipeline = create_pipeline(device, &self.layout, format);
        self.border_pipeline = create_border_pipeline(
            device,
            &self.layout,
            &self.border_layout,
            format,
        );
        self.flash_pipeline =
            create_flash_pipeline(device, &self.flash_layout, format);
    }

    pub(super) fn set_flash(
        &mut self,
        queue: &wgpu::Queue,
        flash: ScreenFlash,
    ) -> Result<(), RenderError> {
        if !flash
            .color
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
            || !flash.strength.is_finite()
            || !(0.0..=1.0).contains(&flash.strength)
        {
            return Err(RenderError::InvalidScreenFlash);
        }
        self.flash_active = flash.strength > 0.0;
        queue.write_buffer(
            &self.flash_buffer,
            0,
            bytemuck::bytes_of(&FlashUniform {
                color: [
                    flash.color[0],
                    flash.color[1],
                    flash.color[2],
                    flash.strength,
                ],
            }),
        );
        Ok(())
    }

    /// Replaces every image and the palette. Placed sprites are cleared.
    pub(super) fn set_images(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        images: &[ScreenImage<'_>],
        palette: &[u8],
    ) -> Result<(), RenderError> {
        if palette.len() != PALETTE_SIZE as usize * 4 {
            return Err(RenderError::InvalidScreenPalette);
        }
        for image in images {
            let expected = (image.width as usize)
                .checked_mul(image.height as usize)
                .and_then(|texels| texels.checked_mul(2));
            if image.width == 0
                || image.height == 0
                || expected != Some(image.texels.len())
            {
                return Err(RenderError::InvalidScreenImage);
            }
        }
        let maximum = device.limits().max_texture_dimension_2d;
        let sizes: Vec<_> =
            images.iter().map(|image| [image.width, image.height]).collect();
        let (rects, atlas_size) =
            pack(&sizes, maximum).ok_or(RenderError::ScreenAtlasTooLarge)?;
        let mut texels =
            vec![0; atlas_size[0] as usize * atlas_size[1] as usize * 2];
        for (image, rect) in images.iter().zip(&rects) {
            let row_bytes = image.width as usize * 2;
            for (row, source) in
                image.texels.chunks_exact(row_bytes).enumerate()
            {
                let start = ((rect[1] as usize + row) * atlas_size[0] as usize
                    + rect[0] as usize)
                    * 2;
                if let Some(target) = texels.get_mut(start..start + row_bytes) {
                    target.copy_from_slice(source);
                }
            }
        }
        let texture = upload(
            device,
            queue,
            "Redlink screen atlas",
            atlas_size,
            wgpu::TextureFormat::Rg8Unorm,
            &texels,
        );
        let palette_texture = upload(
            device,
            queue,
            "Redlink screen palette",
            [PALETTE_SIZE, 1],
            wgpu::TextureFormat::Rgba8UnormSrgb,
            palette,
        );
        let view = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink screen bindings"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(
                        &texture,
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view(
                        &palette_texture,
                    )),
                },
            ],
        });
        self.atlas = Some(Atlas {
            _texture: texture,
            _palette: palette_texture,
            bind_group,
            rects,
        });
        self.border_rect = None;
        self.border_bind_group =
            Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Redlink screen-border bindings"),
                layout: &self.border_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.border_buffer.as_entire_binding(),
                }],
            }));
        self.sprite_count = 0;
        Ok(())
    }

    /// Replaces the images placed on the screen this frame.
    pub(super) fn set_sprites(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sprites: &[ScreenSprite],
    ) -> Result<(), RenderError> {
        let rects =
            self.atlas.as_ref().map_or(&[][..], |atlas| atlas.rects.as_slice());
        let instances = sprites
            .iter()
            .map(|sprite| {
                let rect = usize::try_from(sprite.image)
                    .ok()
                    .and_then(|image| rects.get(image))
                    .ok_or(RenderError::InvalidScreenSprite)?;
                if !sprite.position.iter().all(|value| value.is_finite())
                    || !sprite
                        .scale
                        .iter()
                        .all(|value| value.is_finite() && *value > 0.0)
                {
                    return Err(RenderError::InvalidScreenSprite);
                }
                Ok(GpuSprite {
                    position: sprite.position,
                    scale: sprite.scale,
                    rect: *rect,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let count = u32::try_from(instances.len())
            .map_err(|_| RenderError::InvalidScreenSprite)?;
        if instances.len() > self.sprite_capacity {
            let capacity = instances.len().next_power_of_two();
            self.sprites =
                Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Redlink screen sprites"),
                    size: (capacity * std::mem::size_of::<GpuSprite>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX
                        | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.sprite_capacity = capacity;
        }
        if let Some(buffer) = &self.sprites
            && !instances.is_empty()
        {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&instances));
        }
        self.sprite_count = count;
        Ok(())
    }

    pub(super) fn set_border_fill(
        &mut self,
        image: Option<u32>,
    ) -> Result<(), RenderError> {
        let rects =
            self.atlas.as_ref().map_or(&[][..], |atlas| atlas.rects.as_slice());
        self.border_rect = match image {
            Some(image) => Some(
                *rects
                    .get(usize::try_from(image).unwrap_or(usize::MAX))
                    .ok_or(RenderError::InvalidScreenSprite)?,
            ),
            None => None,
        };
        Ok(())
    }

    /// Records screen overlays and the optional border fill over `view`.
    pub(super) fn record_pass(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (width, height): (u32, u32),
        border_viewport: Option<(u32, u32, u32, u32)>,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        if !self.has_draw_work() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Redlink screen pass"),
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
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.draw(queue, &mut pass, width, height, border_viewport);
    }

    pub(super) fn has_sprites(&self) -> bool {
        self.sprite_count > 0 && self.atlas.is_some()
    }

    pub(super) fn has_draw_work(&self) -> bool {
        self.flash_active || self.has_sprites() || self.border_rect.is_some()
    }

    pub(super) fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        width: u32,
        height: u32,
        border_viewport: Option<(u32, u32, u32, u32)>,
    ) {
        if self.flash_active {
            pass.set_pipeline(&self.flash_pipeline);
            pass.set_bind_group(0, &self.flash_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if let (
            Some((x, y, width, height)),
            Some(rect),
            Some(atlas),
            Some(bindings),
        ) = (
            border_viewport,
            self.border_rect,
            &self.atlas,
            &self.border_bind_group,
        ) {
            queue.write_buffer(
                &self.border_buffer,
                0,
                bytemuck::bytes_of(&BorderUniform {
                    viewport: [x, y, width, height],
                    flat: rect,
                }),
            );
            pass.set_pipeline(&self.border_pipeline);
            pass.set_bind_group(0, &atlas.bind_group, &[]);
            pass.set_bind_group(1, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        let (Some(atlas), Some(sprites)) = (&self.atlas, &self.sprites) else {
            return;
        };
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&transform(width, height)),
        );
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &atlas.bind_group, &[]);
        pass.set_vertex_buffer(0, sprites.slice(..));
        pass.draw(0..6, 0..self.sprite_count);
    }
}

/// Maps viewport-sized logical coordinates to device coordinates.
fn transform(width: u32, height: u32) -> ScreenUniform {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    ScreenUniform {
        origin: [-1.0, 1.0],
        scale: [
            2.0 * height / (width * SCREEN_WIDTH_AT_HEIGHT),
            -2.0 / SCREEN_HEIGHT,
        ],
    }
}

/// Logical width and height that fill the complete surface while retaining
/// Doom's classic pixel aspect ratio for WAD pictures.
#[must_use]
pub fn screen_space_size(width: u32, height: u32) -> [f32; 2] {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    [aspect * SCREEN_WIDTH_AT_HEIGHT, SCREEN_HEIGHT]
}

/// Converts physical pixel coordinates of a frame to viewport logical units.
#[must_use]
pub fn screen_position(device: [f32; 2], width: u32, height: u32) -> [f32; 2] {
    let [screen_width, screen_height] = screen_space_size(width, height);
    [
        device[0] * screen_width / width.max(1) as f32,
        device[1] * screen_height / height.max(1) as f32,
    ]
}

/// Converts normalized device coordinates to viewport logical coordinates.
#[must_use]
pub fn screen_ndc_position(ndc: [f32; 2], width: u32, height: u32) -> [f32; 2] {
    let transform = transform(width, height);
    [
        (ndc[0] - transform.origin[0]) / transform.scale[0],
        (ndc[1] - transform.origin[1]) / transform.scale[1],
    ]
}

/// Packs images into shelves, tallest first. Returns each image's atlas
/// rectangle in input order and the atlas size, or `None` when the atlas
/// would exceed `maximum` texels per side.
fn pack(sizes: &[[u32; 2]], maximum: u32) -> Option<(Vec<[u32; 4]>, [u32; 2])> {
    let widest = sizes.iter().map(|size| size[0]).max().unwrap_or(1);
    if widest > maximum || maximum == 0 {
        return None;
    }
    let mut width = ATLAS_WIDTH.min(maximum).max(widest);
    loop {
        if let Some(atlas) = pack_at_width(sizes, width, maximum) {
            return Some(atlas);
        }
        if width == maximum {
            return None;
        }
        width = width.saturating_mul(2).min(maximum);
    }
}

fn pack_at_width(
    sizes: &[[u32; 2]],
    width: u32,
    maximum: u32,
) -> Option<(Vec<[u32; 4]>, [u32; 2])> {
    let mut order: Vec<_> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| {
        std::cmp::Reverse(sizes.get(index).map_or(0, |size| size[1]))
    });
    let mut rects = vec![[0; 4]; sizes.len()];
    let (mut x, mut y, mut shelf) = (0_u32, 0_u32, 0_u32);
    for index in order {
        let [w, h] = *sizes.get(index)?;
        if w > width || h > maximum {
            return None;
        }
        if x.checked_add(w)? > width {
            y = y.checked_add(shelf)?;
            (x, shelf) = (0, 0);
        }
        *rects.get_mut(index)? = [x, y, w, h];
        x = x.checked_add(w)?;
        shelf = shelf.max(h);
    }
    let height = y.checked_add(shelf)?.max(1);
    (height <= maximum).then_some((rects, [width, height]))
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    data: &[u8],
) -> wgpu::Texture {
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        data,
    )
}

fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader =
        device.create_shader_module(wgpu::include_wgsl!("screen.wgsl"));
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink screen pipeline layout"),
            bind_group_layouts: &[Some(layout)],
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
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32x4],
            })],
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

fn create_border_pipeline(
    device: &wgpu::Device,
    atlas_layout: &wgpu::BindGroupLayout,
    border_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader =
        device.create_shader_module(wgpu::include_wgsl!("screen_border.wgsl"));
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink screen-border pipeline layout"),
            bind_group_layouts: &[Some(atlas_layout), Some(border_layout)],
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink screen-border pipeline"),
        layout: Some(&layout),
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

fn create_flash_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader =
        device.create_shader_module(wgpu::include_wgsl!("screen_flash.wgsl"));
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink screen-flash pipeline layout"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink screen-flash pipeline"),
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
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests;
