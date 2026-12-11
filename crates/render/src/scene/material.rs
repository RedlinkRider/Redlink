use wgpu::util::DeviceExt;

use crate::{
    LIGHT_ROWS, PALETTE_SIZE, RenderError, SceneColormap, SceneMaterial,
};

pub(super) struct UploadedMaterial {
    _texture: wgpu::Texture,
    _sky_cap: wgpu::Buffer,
    pub(super) bind_group: wgpu::BindGroup,
    /// Whether some texels are transparent, so drawing must discard them.
    pub(super) masked: bool,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SkyUniform {
    caps: [[f32; 4]; 2],
    projection: [u32; 4],
}

pub(super) fn upload_material(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    material: &SceneMaterial<'_>,
    lit_row: &[u8],
) -> Result<UploadedMaterial, RenderError> {
    crate::image::validate_texel_data(
        material.width,
        material.height,
        2,
        material.texels.len(),
    )?;
    let sky_cap =
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Redlink sky cap colours"),
            contents: bytemuck::bytes_of(&SkyUniform {
                caps: sky_cap_indices(material, lit_row),
                projection: [u32::from(material.sky_projection), 0, 0, 0],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
    let maximum = device.limits().max_texture_dimension_2d;
    if material.width > maximum || material.height > maximum {
        return Err(RenderError::ImageExceedsDeviceLimit {
            width: material.width,
            height: material.height,
            maximum,
        });
    }
    let size = wgpu::Extent3d {
        width: material.width,
        height: material.height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Redlink wall material"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        material.texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(material.width * 2),
            rows_per_image: Some(material.height),
        },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Redlink wall material sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Redlink wall material bindings"),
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
            wgpu::BindGroupEntry {
                binding: 2,
                resource: sky_cap.as_entire_binding(),
            },
        ],
    });
    Ok(UploadedMaterial {
        _texture: texture,
        _sky_cap: sky_cap,
        bind_group,
        masked: cuts_out(material),
    })
}

/// Whether drawing must discard some of the material's texels: those of a
/// cut-out material that are transparent. Solid uses show palette index 0.
fn cuts_out(material: &SceneMaterial<'_>) -> bool {
    material.cut_out && has_transparent_texels(material.texels)
}

/// Uploads the lit palette the fragment shader resolves colours from.
pub(super) fn upload_colormap(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    colormap: SceneColormap<'_>,
) -> Result<wgpu::Texture, RenderError> {
    if colormap.rows < LIGHT_ROWS {
        return Err(RenderError::TooFewColormapRows {
            rows: colormap.rows,
            required: LIGHT_ROWS,
        });
    }
    crate::image::validate_image_data(
        PALETTE_SIZE,
        colormap.rows,
        colormap.pixels.len(),
    )?;
    let maximum = device.limits().max_texture_dimension_2d;
    if colormap.rows > maximum {
        return Err(RenderError::ImageExceedsDeviceLimit {
            width: PALETTE_SIZE,
            height: colormap.rows,
            maximum,
        });
    }
    let size = wgpu::Extent3d {
        width: PALETTE_SIZE,
        height: colormap.rows,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Redlink scene colormap"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        colormap.pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(PALETTE_SIZE * 4),
            rows_per_image: Some(colormap.rows),
        },
        size,
    );
    Ok(texture)
}

/// The sky's edges in its texture: the first row with any covered texel
/// and one past the last. A sky patch can be shorter than its texture, as
/// Doom's `SKY1` is, leaving transparent rows that are no part of the sky.
/// A texture with nothing covered spans its whole height.
pub(super) fn sky_edges(material: &SceneMaterial<'_>) -> [u32; 2] {
    let width = material.width as usize * 2;
    let covered = |row: &u32| {
        let start = *row as usize * width;
        material.texels.get(start..start + width).is_some_and(|row| {
            row.as_chunks::<2>().0.iter().any(|[_, coverage]| *coverage != 0)
        })
    };
    let first = (0..material.height).find(covered);
    let last = (0..material.height).rev().find(covered);
    match (first, last) {
        (Some(first), Some(last)) => [first, last + 1],
        _ => [0, material.height],
    }
}

/// Texture rows at each edge of the sky that its cap colour averages, as
/// Helion's sky does; never more than half the sky.
const SKY_CAP_ROWS: u32 = 24;

/// Cap colours of a sky drawn with `material`, top then bottom: the average
/// linear colour of the covered texels in the [`SKY_CAP_ROWS`] rows inside
/// each of its edges (see [`sky_edges`]) at full brightness, black for rows
/// with none. The fourth component is the edge itself: the top row, and one
/// past the bottom row. `lit_row` is the brightest colormap row, RGBA8 sRGB.
fn sky_cap_colors(
    material: &SceneMaterial<'_>,
    lit_row: &[u8],
) -> [[f32; 4]; 2] {
    let [top, bottom] = sky_edges(material);
    let rows = ((bottom - top) / 2).clamp(1, SKY_CAP_ROWS);
    let width = material.width as usize * 2;
    [(top, top), (bottom.saturating_sub(rows), bottom)].map(|(first, edge)| {
        let start = first as usize * width;
        let end = start + rows as usize * width;
        let texels = material.texels.get(start..end).unwrap_or(&[]);
        let [red, green, blue] = average_color(texels, lit_row);
        [red, green, blue, edge as f32]
    })
}

/// [`sky_cap_colors`] as the palette index nearest each colour, in the
/// first component, so the shader looks the caps up through the current
/// palette and colormap as it does the sky, as Helion does.
fn sky_cap_indices(
    material: &SceneMaterial<'_>,
    lit_row: &[u8],
) -> [[f32; 4]; 2] {
    sky_cap_colors(material, lit_row).map(|[red, green, blue, edge]| {
        [f32::from(nearest_index([red, green, blue], lit_row)), 0.0, 0.0, edge]
    })
}

/// The palette index whose linear colour lies nearest `color`.
fn nearest_index(color: [f32; 3], lit_row: &[u8]) -> u8 {
    let distance = |entry: &[u8; 4]| {
        color
            .iter()
            .zip(entry)
            .map(|(wanted, channel)| {
                (wanted - srgb_to_linear(*channel)).powi(2)
            })
            .sum::<f32>()
    };
    lit_row
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
        .and_then(|(index, _)| u8::try_from(index).ok())
        .unwrap_or(0)
}

/// Average linear colour of the covered texels of some texture rows.
fn average_color(texels: &[u8], lit_row: &[u8]) -> [f32; 3] {
    let mut sum = [0.0_f32; 3];
    let mut covered = 0_u32;
    for [index, coverage] in texels.as_chunks::<2>().0 {
        let Some([red, green, blue, _]) = lit_row
            .as_chunks::<4>()
            .0
            .get(usize::from(*index))
            .filter(|_| *coverage != 0)
        else {
            continue;
        };
        for (total, channel) in sum.iter_mut().zip([red, green, blue]) {
            *total += srgb_to_linear(*channel);
        }
        covered += 1;
    }
    let count = covered.max(1) as f32;
    sum.map(|total| total / count)
}

fn srgb_to_linear(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// Whether any texel of two-byte (index, coverage) `texels` is transparent
/// to the scene shader, which treats coverage below one half as a hole.
fn has_transparent_texels(texels: &[u8]) -> bool {
    texels.as_chunks::<2>().0.iter().any(|[_, coverage]| *coverage < 128)
}

#[cfg(test)]
mod tests;
