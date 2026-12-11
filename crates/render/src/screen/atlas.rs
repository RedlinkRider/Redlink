use wgpu::util::DeviceExt;

use super::ScreenRenderer;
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
        self.sprite_count = 0;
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
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        data,
    )
}
