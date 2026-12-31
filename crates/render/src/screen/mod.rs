//! Paletted images on a viewport-sized logical screen.
//!
//! The logical height is normalized to 200 units and its width follows the
//! complete surface aspect ratio. Doom's 320x200 art therefore keeps its
//! classic 4:3 display shape at a 4:3 viewport, while wider viewports gain
//! additional horizontal layout space. Images are packed once into one atlas,
//! and every placed image is one instance of one draw.

use bytemuck::{Pod, Zeroable};

use crate::gpu::{self, InstanceBuffer};
use crate::map::MapRenderer;
use crate::tint::Tints;
use crate::view::PixelRect;
use crate::{RenderError, ScreenFlash, ScreenShade, ScreenSprite, SurfaceSize};

pub(crate) mod atlas;
mod pipelines;

use atlas::Atlas;
use pipelines::{
    create_border_pipeline, create_flash_pipeline, create_fuzz_pipeline,
    create_pipeline,
};

/// Consecutive sprites drawn alike.
#[derive(Clone, Debug, PartialEq)]
struct SpriteRun {
    range: std::ops::Range<u32>,
    /// Drawn as fuzz over the scene copy.
    fuzz: bool,
    /// Part of the view, as the weapon is, so clipped to a reduced view.
    in_view: bool,
    /// Clipped to the centred page frame.
    framed: bool,
    /// The rectangle of the small map, in screen units; it is not a sprite.
    small_map: Option<[[f32; 2]; 2]>,
}

/// What one frame's screen is drawn onto.
pub(super) struct ScreenTarget<'a> {
    pub(super) view: &'a wgpu::TextureView,
    /// Size of `view` in device pixels.
    pub(super) size: SurfaceSize,
    /// The scene or map the border fill surrounds, when it shows.
    pub(super) bordered: Option<PixelRect>,
    /// The scene copy that fuzz samples.
    pub(super) scene_copy: Option<&'a wgpu::BindGroup>,
    /// The map that the small one is drawn from, unless it fills the view.
    pub(super) map: Option<&'a MapRenderer>,
    pub(super) format: wgpu::TextureFormat,
}

/// The screen shader with the shared functions for fuzz and true colors.
pub(super) const SCREEN_SHADER: &str = concat!(
    include_str!("screen.wgsl"),
    include_str!("../fuzz.wgsl"),
    include_str!("../tint.wgsl"),
);

const BORDER_SHADER: &str = concat!(
    include_str!("../screen_border.wgsl"),
    include_str!("../tint.wgsl")
);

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
    shares: [f32; 2],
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
    /// Device pixels per texel, then the page's top-left corner.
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
    /// Its place in the atlas and the size of its texels.
    border_image: Option<([u32; 4], [f32; 2])>,
    flash_layout: wgpu::BindGroupLayout,
    flash_pipeline: wgpu::RenderPipeline,
    flash_buffer: wgpu::Buffer,
    flash_bind_group: wgpu::BindGroup,
    flash_active: bool,
    uniform: wgpu::Buffer,
    atlas: Option<Atlas>,
    sprites: InstanceBuffer,
    /// Runs of sprites in draw order.
    runs: Vec<SpriteRun>,
    /// The fuzz pipeline, when the surface can be copied.
    fuzz: Option<wgpu::RenderPipeline>,
}

/// The texels of the image at `rect` in the atlas that a sprite's `part` of
/// it takes. Texels of larger pictures are smaller than the units of a part.
fn part_of(rect: [u32; 4], texel_size: [f32; 2], part: [u32; 4]) -> [u32; 4] {
    let [x, y, width, height] = rect;
    let [left, top, part_width, part_height] = part;
    let along = |from: u32, length: u32, texel: f32, all: u32| {
        let texels = |units: u32| (units as f32 / texel).round() as u32;
        let start = texels(from).min(all);
        (start, texels(length).min(all - start))
    };
    let [across, down] = texel_size;
    let (left, width) = along(left, part_width, across, width);
    let (top, height) = along(top, part_height, down, height);
    [x + left, y + top, width, height]
}

impl ScreenRenderer {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink screen layout"),
                entries: &[
                    gpu::uniform_entry(0, wgpu::ShaderStages::VERTEX),
                    gpu::texture_entry(1),
                    gpu::texture_entry(2),
                    gpu::texture_entry(3),
                    gpu::texture_entry(4),
                ],
            });
        let uniform = gpu::uniform_buffer(
            device,
            "Redlink screen transform",
            std::mem::size_of::<ScreenUniform>(),
        );
        let pipeline = create_pipeline(device, &layout, format);
        let border_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink screen-border layout"),
                entries: &[gpu::uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
            });
        let border_buffer = gpu::uniform_buffer(
            device,
            "Redlink screen-border transform",
            std::mem::size_of::<BorderUniform>(),
        );
        let border_pipeline =
            create_border_pipeline(device, &layout, &border_layout, format);
        let flash_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink screen-flash layout"),
                entries: &[gpu::uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
            });
        let flash_buffer = gpu::uniform_buffer(
            device,
            "Redlink screen-flash colour",
            std::mem::size_of::<FlashUniform>(),
        );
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
            border_image: None,
            flash_layout,
            flash_pipeline,
            flash_buffer,
            flash_bind_group,
            flash_active: false,
            uniform,
            atlas: None,
            sprites: InstanceBuffer::new("Redlink screen sprites"),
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
        let palette_rows =
            self.atlas.as_ref().map_or(0, |atlas| atlas.palette_rows);
        let instances = sprites
            .iter()
            .map(|sprite| {
                let (rect, [texel_width, texel_height]) =
                    if sprite.shade == ScreenShade::SmallMap {
                        ([0; 4], [1.0; 2])
                    } else {
                        self.image(sprite.image)?
                    };
                let rect = sprite.part.map_or(rect, |part| {
                    part_of(rect, [texel_width, texel_height], part)
                });
                let [scale_x, scale_y] = sprite.scale;
                if !sprite.position.iter().all(|value| value.is_finite())
                    || !(scale_x.is_finite() && scale_x != 0.0)
                    || !(scale_y.is_finite() && scale_y > 0.0)
                {
                    return Err(RenderError::InvalidScreenSprite);
                }
                let palette_row = match sprite.shade {
                    ScreenShade::GoldTranslation => Some(0x10000),
                    ScreenShade::Colormap(row)
                    | ScreenShade::Translucent(row, _) => {
                        row.checked_add(1).filter(|row| *row < palette_rows)
                    }
                    ScreenShade::Plain
                    | ScreenShade::PlainTranslucent(_)
                    | ScreenShade::Fuzz
                    | ScreenShade::SmallMap => Some(0),
                }
                .ok_or(RenderError::InvalidScreenSprite)?;
                let shares = match sprite.shade {
                    ScreenShade::Translucent(_, it)
                    | ScreenShade::PlainTranslucent(it) => [it.front, it.back],
                    _ => [1.0, 0.0],
                };
                Ok(GpuSprite {
                    position: sprite.position,
                    scale: [scale_x * texel_width, scale_y * texel_height],
                    rect,
                    palette_row,
                    shares,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.sprites
            .write(device, queue, &instances)
            .map_err(|_| RenderError::InvalidScreenSprite)?;
        self.runs.clear();
        for (index, sprite) in (0..self.sprites.count()).zip(sprites) {
            let fuzz = sprite.shade == ScreenShade::Fuzz;
            let in_view = matches!(
                sprite.shade,
                ScreenShade::Fuzz
                    | ScreenShade::Colormap(_)
                    | ScreenShade::Translucent(..)
            );
            let framed = sprite.framed;
            let [x, y] = sprite.position;
            let [across, down] = sprite.scale;
            let small_map = (sprite.shade == ScreenShade::SmallMap)
                .then_some([[x, y], [x + across, y + down]]);
            match self.runs.last_mut() {
                Some(run)
                    if run.fuzz == fuzz
                        && run.in_view == in_view
                        && run.framed == framed
                        && run.small_map.is_none()
                        && small_map.is_none() =>
                {
                    run.range.end = index + 1;
                }
                _ => self.runs.push(SpriteRun {
                    range: index..index + 1,
                    fuzz,
                    in_view,
                    framed,
                    small_map,
                }),
            }
        }
        Ok(())
    }

    /// Rewrites the plain palette and its lit rows with another PLAYPAL
    /// palette's.
    pub(super) fn tints(&self) -> Option<&Tints> {
        self.atlas.as_ref()?.tints.as_ref()
    }

    pub(super) fn set_palette(
        &self,
        queue: &wgpu::Queue,
        palette: &[u8],
    ) -> Result<(), RenderError> {
        self.atlas.as_ref().map_or(Ok(()), |atlas| {
            // Unlike the scene's, this table never gets rows of a map.
            let size = atlas.palette.size();
            if palette.len() != (size.width * size.height * 4) as usize {
                return Err(RenderError::InvalidScreenPalette);
            }
            crate::image::rewrite_palette_rows(queue, &atlas.palette, palette)
        })
    }

    pub(super) fn set_border_fill(
        &mut self,
        image: Option<u32>,
    ) -> Result<(), RenderError> {
        self.border_image = image.map(|image| self.image(image)).transpose()?;
        Ok(())
    }

    /// Where an uploaded image lies in the atlas, and the size of its texels.
    fn image(&self, image: u32) -> Result<([u32; 4], [f32; 2]), RenderError> {
        self.atlas
            .as_ref()
            .zip(usize::try_from(image).ok())
            .and_then(|(atlas, image)| {
                let rect = atlas.rects.get(image)?;
                Some((*rect, *atlas.texel_sizes.get(image)?))
            })
            .ok_or(RenderError::InvalidScreenSprite)
    }

    /// Records the screen flash, the border fill and the sprites.
    pub(super) fn record_pass(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &ScreenTarget<'_>,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        if !self.has_draw_work() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Redlink screen pass"),
            color_attachments: &[Some(gpu::color_attachment(
                target.view,
                wgpu::LoadOp::Load,
            ))],
            depth_stencil_attachment: None,
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.draw(queue, &mut pass, target);
    }

    pub(super) fn has_sprites(&self) -> bool {
        self.sprites.count() > 0 && self.atlas.is_some()
    }

    pub(super) fn has_draw_work(&self) -> bool {
        self.flash_active || self.has_sprites() || self.border_image.is_some()
    }

    fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        target: &ScreenTarget<'_>,
    ) {
        let SurfaceSize { width, height } = target.size;
        if self.flash_active {
            pass.set_pipeline(&self.flash_pipeline);
            pass.set_bind_group(0, &self.flash_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if let (
            Some(area),
            Some((flat, [texel_width, texel_height])),
            Some(atlas),
            Some(bindings),
        ) = (
            target.bordered,
            self.border_image,
            &self.atlas,
            &self.border_bind_group,
        ) {
            let [unit_width, unit_height, left, top] =
                page_texels(width, height);
            queue.write_buffer(
                &self.border_buffer,
                0,
                bytemuck::bytes_of(&BorderUniform {
                    viewport: [area.x, area.y, area.width, area.height],
                    flat,
                    page: [
                        unit_width * texel_width,
                        unit_height * texel_height,
                        left,
                        top,
                    ],
                }),
            );
            pass.set_pipeline(&self.border_pipeline);
            pass.set_bind_group(0, &atlas.bind_group, &[]);
            pass.set_bind_group(1, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        let (Some(atlas), Some(sprites)) = (&self.atlas, self.sprites.buffer())
        else {
            return;
        };
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&transform(width, height)),
        );
        let start = |pass: &mut wgpu::RenderPass<'_>| {
            pass.set_bind_group(0, &atlas.bind_group, &[]);
            pass.set_vertex_buffer(0, sprites.slice(..));
        };
        start(pass);
        for run in &self.runs {
            if let Some(corners) = run.small_map {
                if let Some(map) = target.map {
                    let unit = height as f32;
                    let unit =
                        [unit / SCREEN_WIDTH_AT_HEIGHT, unit / SCREEN_HEIGHT];
                    let corners =
                        corners.map(|[x, y]| [x * unit[0], y * unit[1]]);
                    map.draw_small(
                        queue,
                        pass,
                        target.format,
                        target.size,
                        corners,
                    );
                    start(pass);
                }
                continue;
            }
            match (run.fuzz, &self.fuzz, target.scene_copy) {
                (true, Some(pipeline), Some(copy)) => {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(1, copy, &[]);
                }
                _ => pass.set_pipeline(&self.pipeline),
            }
            let clip = target
                .bordered
                .filter(|_| run.in_view)
                .or_else(|| run.framed.then(|| page_frame(width, height)))
                .unwrap_or(PixelRect::whole(width, height));
            pass.set_scissor_rect(clip.x, clip.y, clip.width, clip.height);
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
    PixelRect {
        x: (width - frame_width) / 2,
        y: (height - frame_height) / 2,
        width: frame_width,
        height: frame_height,
    }
}

/// Logical width and height that fill the complete surface while retaining
/// Doom's classic pixel aspect ratio for WAD pictures.
///
/// ```
/// use redlink_render::{screen_ndc_position, screen_position, screen_space_size};
///
/// // The classic screen, and more room to the sides on a wide one.
/// assert_eq!(screen_space_size(1600, 1200), [320.0, 200.0]);
/// let [width, height] = screen_space_size(1920, 1080);
/// assert!(width > 426.0 && height == 200.0);
///
/// // The pointer in the lower right corner, and the middle of the frame.
/// assert_eq!(screen_position([1600.0, 1200.0], 1600, 1200), [320.0, 200.0]);
/// let [x, y] = screen_ndc_position([0.0, 0.0], 1600, 1200);
/// assert!((x - 160.0).abs() < 0.01 && (y - 100.0).abs() < 0.01);
/// ```
#[must_use]
pub fn screen_space_size(width: u32, height: u32) -> [f32; 2] {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    [aspect * SCREEN_WIDTH_AT_HEIGHT, SCREEN_HEIGHT]
}

/// Converts physical pixel coordinates of a frame to viewport logical units.
/// See the [example](screen_space_size).
#[must_use]
pub fn screen_position(device: [f32; 2], width: u32, height: u32) -> [f32; 2] {
    let [screen_width, screen_height] = screen_space_size(width, height);
    [
        device[0] * screen_width / width.max(1) as f32,
        device[1] * screen_height / height.max(1) as f32,
    ]
}

/// Converts normalized device coordinates to viewport logical coordinates.
/// See the [example](screen_space_size).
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
