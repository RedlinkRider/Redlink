//! Packs screen images into one texture.

use super::ScreenRenderer;
use crate::gpu;
use crate::image::validate_texel_data;
use crate::tint::Tints;
use crate::{PALETTE_SIZE, RenderError, ScreenImage};

/// Width of atlas shelves when no image is wider.
const ATLAS_WIDTH: u32 = 1024;

pub(super) struct Atlas {
    _texture: wgpu::Texture,
    pub(super) palette: wgpu::Texture,
    /// Light on true colors, if an image has any.
    pub(super) tints: Option<Tints>,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) rects: Vec<[u32; 4]>,
    /// The size each image is drawn at, for one of its texels.
    pub(super) texel_sizes: Vec<[f32; 2]>,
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
        tints: Option<Tints>,
    ) -> Result<(), RenderError> {
        let row_bytes = PALETTE_SIZE as usize * 4;
        let palette_rows = u32::try_from(palette.len() / row_bytes)
            .map_err(|_| RenderError::InvalidScreenPalette)?;
        if palette.is_empty() || !palette.len().is_multiple_of(row_bytes) {
            return Err(RenderError::InvalidScreenPalette);
        }
        for image in images {
            let size = [image.width, image.height];
            validate(size, image.texels, image.colors)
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
        let colors = upload_colors(
            device,
            queue,
            atlas_size,
            rects.iter().zip(images.iter().map(|image| image.colors)),
        );
        let views = views([
            &texture,
            &palette_texture,
            colors.as_ref().unwrap_or(&Tints::unused(device)),
            tints.as_ref().map_or(&Tints::unused(device), Tints::texture),
        ]);
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: self.uniform.as_entire_binding(),
        }];
        entries.extend(view_entries(&views));
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink screen bindings"),
            layout: &self.layout,
            entries: &entries,
        });
        self.atlas = Some(Atlas {
            _texture: texture,
            palette: palette_texture,
            tints,
            bind_group,
            rects,
            texel_sizes: images.iter().map(texel_size).collect(),
            palette_rows,
        });
        self.border_image = None;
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

fn texel_size(image: &ScreenImage<'_>) -> [f32; 2] {
    image.drawn_size.map_or([1.0; 2], |[width, height]| {
        [width as f32 / image.width as f32, height as f32 / image.height as f32]
    })
}

/// Fails if an image does not have a texel, and a color if any, per pixel.
pub(crate) fn validate(
    [width, height]: [u32; 2],
    texels: &[u8],
    colors: Option<&[[u8; 4]]>,
) -> Result<(), RenderError> {
    validate_texel_data(width, height, 2, texels.len())?;
    colors.map_or(Ok(()), |colors| {
        validate_texel_data(width, height, 4, colors.as_flattened().len())
    })
}

/// The textures of an atlas: texels, palette, true colors and tints.
pub(crate) fn views(textures: [&wgpu::Texture; 4]) -> [wgpu::TextureView; 4] {
    textures.map(|texture| {
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    })
}

/// Binds them, from binding 1 on.
pub(crate) fn view_entries(
    views: &[wgpu::TextureView; 4],
) -> impl Iterator<Item = wgpu::BindGroupEntry<'_>> {
    (1..).zip(views).map(|(binding, view)| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    })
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
