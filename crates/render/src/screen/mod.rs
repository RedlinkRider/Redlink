//! Paletted images on a viewport-sized logical screen.
//!
//! The logical height is normalized to 200 units and its width follows the
//! complete surface aspect ratio. Doom's 320x200 art therefore keeps its
//! classic 4:3 display shape at a 4:3 viewport, while wider viewports gain
//! additional horizontal layout space. Images are packed once into one atlas,
//! and every placed image is one instance of one draw.

use bytemuck::{Pod, Zeroable};

use crate::{RenderError, ScreenFlash, ScreenShade, ScreenSprite};

pub(crate) mod atlas;
mod pipelines;

use atlas::Atlas;
use pipelines::{
    create_border_pipeline, create_flash_pipeline, create_fuzz_pipeline,
    create_pipeline,
};

/// Consecutive sprites drawn alike.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SpriteRun {
    range: std::ops::Range<u32>,
    /// Drawn as fuzz over the scene copy.
    fuzz: bool,
    /// Part of the view, as the weapon is, so clipped to a reduced view.
    in_view: bool,
    /// Clipped to the centred page frame.
    framed: bool,
}

/// A device-pixel rectangle: x, y, width and height.
type PixelRect = (u32, u32, u32, u32);

/// The screen shader with the shared fuzz functions.
pub(super) const SCREEN_SHADER: &str =
    concat!(include_str!("screen.wgsl"), include_str!("../fuzz.wgsl"));

/// Logical height used by screen layouts, independent of surface resolution.
const SCREEN_HEIGHT: f32 = 200.0;
/// Logical width at the reference height preserves classic 4:3 pixel shape.
const SCREEN_WIDTH_AT_HEIGHT: f32 = 240.0;
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct GpuSprite {
    position: [f32; 2],
    scale: [f32; 2],
    rect: [u32; 4],
    palette_row: u32,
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
    /// Device pixels per page unit, then the page's top-left corner.
    page: [f32; 4],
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
    /// Runs of sprites in draw order.
    runs: Vec<SpriteRun>,
    /// The fuzz pipeline, when the surface can be copied.
    fuzz: Option<wgpu::RenderPipeline>,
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
            runs: Vec::new(),
            fuzz: None,
        }
    }

    /// Draws fuzz sprites over the scene copy bound with `copy_layout`;
    /// without one they are drawn plain.
    pub(super) fn set_fuzz(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        copy_layout: Option<&wgpu::BindGroupLayout>,
    ) {
        self.fuzz = copy_layout.map(|copy_layout| {
            create_fuzz_pipeline(device, &self.layout, copy_layout, format)
        });
    }

    /// Whether any sprite is drawn as fuzz.
    pub(super) fn has_fuzz(&self) -> bool {
        self.fuzz.is_some() && self.runs.iter().any(|run| run.fuzz)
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

    /// Replaces the images placed on the screen this frame.
    pub(super) fn set_sprites(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sprites: &[ScreenSprite],
    ) -> Result<(), RenderError> {
        let rects =
            self.atlas.as_ref().map_or(&[][..], |atlas| atlas.rects.as_slice());
        let palette_rows =
            self.atlas.as_ref().map_or(0, |atlas| atlas.palette_rows);
        let instances = sprites
            .iter()
            .map(|sprite| {
                let rect = usize::try_from(sprite.image)
                    .ok()
                    .and_then(|image| rects.get(image))
                    .ok_or(RenderError::InvalidScreenSprite)?;
                let [scale_x, scale_y] = sprite.scale;
                if !sprite.position.iter().all(|value| value.is_finite())
                    || !(scale_x.is_finite() && scale_x != 0.0)
                    || !(scale_y.is_finite() && scale_y > 0.0)
                {
                    return Err(RenderError::InvalidScreenSprite);
                }
                let palette_row = match sprite.shade {
                    ScreenShade::GoldTranslation => Some(0x10000),
                    ScreenShade::Colormap(row) => {
                        row.checked_add(1).filter(|row| *row < palette_rows)
                    }
                    ScreenShade::Plain | ScreenShade::Fuzz => Some(0),
                }
                .ok_or(RenderError::InvalidScreenSprite)?;
                Ok(GpuSprite {
                    position: sprite.position,
                    scale: sprite.scale,
                    rect: *rect,
                    palette_row,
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
        self.runs.clear();
        for (index, sprite) in (0..count).zip(sprites) {
            let fuzz = sprite.shade == ScreenShade::Fuzz;
            let in_view =
                fuzz || matches!(sprite.shade, ScreenShade::Colormap(_));
            let framed = sprite.framed;
            match self.runs.last_mut() {
                Some(run)
                    if run.fuzz == fuzz
                        && run.in_view == in_view
                        && run.framed == framed =>
                {
                    run.range.end = index + 1;
                }
                _ => self.runs.push(SpriteRun {
                    range: index..index + 1,
                    fuzz,
                    in_view,
                    framed,
                }),
            }
        }
        Ok(())
    }

    /// Rewrites the plain palette and its lit rows with another PLAYPAL
    /// palette's.
    pub(super) fn set_palette(
        &self,
        queue: &wgpu::Queue,
        palette: &[u8],
    ) -> Result<(), RenderError> {
        self.atlas.as_ref().map_or(Ok(()), |atlas| {
            crate::image::rewrite_palette_rows(queue, &atlas.palette, palette)
        })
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

    /// Records screen overlays and the optional border fill over `view`,
    /// with fuzz sprites over the scene copy bound by `copy`.
    pub(super) fn record_pass(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (width, height): (u32, u32),
        (border_viewport, copy): (Option<PixelRect>, Option<&wgpu::BindGroup>),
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
        self.draw(queue, &mut pass, (width, height), border_viewport, copy);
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
        (width, height): (u32, u32),
        border_viewport: Option<(u32, u32, u32, u32)>,
        copy: Option<&wgpu::BindGroup>,
    ) {
        if self.flash_active {
            pass.set_pipeline(&self.flash_pipeline);
            pass.set_bind_group(0, &self.flash_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if let (
            Some((x, y, view_width, view_height)),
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
                    viewport: [x, y, view_width, view_height],
                    flat: rect,
                    page: page_texels(width, height),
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
        pass.set_bind_group(0, &atlas.bind_group, &[]);
        pass.set_vertex_buffer(0, sprites.slice(..));
        for run in &self.runs {
            match (run.fuzz, &self.fuzz, copy) {
                (true, Some(pipeline), Some(copy)) => {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(1, copy, &[]);
                }
                _ => pass.set_pipeline(&self.pipeline),
            }
            let (x, y, clip_width, clip_height) = border_viewport
                .filter(|_| run.in_view)
                .or_else(|| run.framed.then(|| page_frame(width, height)))
                .unwrap_or((0, 0, width, height));
            pass.set_scissor_rect(x, y, clip_width, clip_height);
            pass.draw(0..6, run.range.clone());
        }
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

/// Device pixels per page unit and the top-left corner of the centred
/// 320-wide page, for flats tiled in page units from that corner.
fn page_texels(width: u32, height: u32) -> [f32; 4] {
    let [screen_width, screen_height] = screen_space_size(width, height);
    let unit_width = width.max(1) as f32 / screen_width;
    let unit_height = height.max(1) as f32 / screen_height;
    let left = (screen_width - 320.0) * 0.5 * unit_width;
    [unit_width, unit_height, left, 0.0]
}

/// The device pixels of the centred 320 by 200 page, shrunk whole when
/// the viewport is narrower than 4:3.
fn page_frame(width: u32, height: u32) -> PixelRect {
    let [screen_width, _] = screen_space_size(width, height);
    let fit = (screen_width / 320.0).min(1.0);
    let frame_width = (320.0 * fit / screen_width * width as f32).round();
    let frame_height = (fit * height as f32).round();
    let frame_width = (frame_width as u32).clamp(1, width.max(1));
    let frame_height = (frame_height as u32).clamp(1, height.max(1));
    (
        (width - frame_width) / 2,
        (height - frame_height) / 2,
        frame_width,
        frame_height,
    )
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

#[cfg(test)]
mod tests;
