//! Packs screen images into one texture.

use super::ScreenRenderer;
use crate::gpu;
use crate::image::validate_texel_data;
use crate::{PALETTE_SIZE, RenderError, ScreenImage};

/// Width of atlas shelves when no image is wider.
const ATLAS_WIDTH: u32 = 1024;

pub(super) struct Atlas {
    _texture: wgpu::Texture,
    pub(super) palette: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) rects: Vec<[u32; 4]>,
    pub(super) palette_rows: u32,
}

impl ScreenRenderer {
    /// Replaces every image and the palette: the plain palette, then any
    /// lit palette rows. Placed sprites are cleared.
    pub(crate) fn set_images(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        images: &[ScreenImage<'_>],
        palette: &[u8],
    ) -> Result<(), RenderError> {
        let row_bytes = PALETTE_SIZE as usize * 4;
        let palette_rows = u32::try_from(palette.len() / row_bytes)
            .map_err(|_| RenderError::InvalidScreenPalette)?;
        if palette.is_empty() || !palette.len().is_multiple_of(row_bytes) {
            return Err(RenderError::InvalidScreenPalette);
        }
        for image in images {
            validate_texel_data(
                image.width,
                image.height,
                2,
                image.texels.len(),
            )
            .map_err(|_| RenderError::InvalidScreenImage)?;
        }
        let maximum = device.limits().max_texture_dimension_2d;
        let sizes: Vec<_> =
            images.iter().map(|image| [image.width, image.height]).collect();
        let (rects, atlas_size) =
            pack(&sizes, maximum).ok_or(RenderError::ScreenAtlasTooLarge)?;
        let texels = fill::<2>(
            atlas_size,
            rects.iter().zip(images.iter().map(|image| image.texels)),
        );
        let texture = gpu::upload_texture(
            device,
            queue,
            "Redlink screen atlas",
            atlas_size,
            wgpu::TextureFormat::Rg8Unorm,
            &texels,
        );
        let palette_texture = gpu::upload_texture(
            device,
            queue,
            "Redlink screen palette",
            [PALETTE_SIZE, palette_rows],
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
            palette: palette_texture,
            bind_group,
            rects,
            palette_rows,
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
        self.sprites.empty();
        Ok(())
    }
}

/// Packs images into shelves, tallest first. Returns each image's atlas
/// rectangle in input order and the atlas size, or `None` when the atlas
/// would exceed `maximum` texels per side.
pub(crate) fn pack(
    sizes: &[[u32; 2]],
    maximum: u32,
) -> Option<(Vec<[u32; 4]>, [u32; 2])> {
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

/// Uploads the true colors of the images of an atlas, each in the rectangle
/// of its texels. `None` if none has any.
pub(crate) fn upload_colors<'a>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: [u32; 2],
    images: impl Iterator<Item = (&'a [u32; 4], Option<&'a [[u8; 4]]>)>,
) -> Option<wgpu::Texture> {
    let mut images = images
        .filter_map(|(rect, colors)| Some((rect, colors?.as_flattened())))
        .peekable();
    images.peek()?;
    Some(gpu::upload_texture(
        device,
        queue,
        "Redlink true color atlas",
        size,
        wgpu::TextureFormat::Rgba8Unorm,
        &fill::<4>(size, images),
    ))
}

/// The texels of an atlas of `size`, with those of each image, of `BYTES`
/// bytes, copied into its rectangle.
pub(crate) fn fill<'a, const BYTES: usize>(
    size: [u32; 2],
    images: impl Iterator<Item = (&'a [u32; 4], &'a [u8])>,
) -> Vec<u8> {
    let [atlas_width, atlas_height] = size.map(|side| side as usize);
    let mut texels = vec![0; atlas_width * atlas_height * BYTES];
    for (rect, image) in images {
        let [x, y, width, _] = rect.map(|value| value as usize);
        let row_bytes = width * BYTES;
        for (row, source) in image.chunks_exact(row_bytes).enumerate() {
            let start = ((y + row) * atlas_width + x) * BYTES;
            if let Some(target) = texels.get_mut(start..start + row_bytes) {
                target.copy_from_slice(source);
            }
        }
    }
    texels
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
