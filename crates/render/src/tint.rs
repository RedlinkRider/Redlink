//! How light changes the colors of true color pictures.
//!
//! A `COLORMAP` only says what light does to the colors of the palette. For
//! any other color, each of its rows is summed up as the matrix that comes
//! closest to doing the same.

use glam::{Mat3, Vec3};

use crate::{ColorBlindFilter, PALETTE_SIZE, gpu, image};

/// Texels per row of the texture: what red, green and blue are made of, and
/// the exponent of the gamma correction.
const COLUMNS: u32 = 4;

/// The matrix of each colormap row, for the shaders. They must use it as
/// `tinted` in `scene.wgsl` does.
pub(super) struct Tints {
    texture: wgpu::Texture,
    fit: Fit,
}

impl Tints {
    /// For the rows of `lit`, RGBA8 colors under each colormap row. The first
    /// row shows true colors as they are, unless the palette changes.
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        lit: &[u8],
        filter: ColorBlindFilter,
        gamma: u8,
    ) -> Self {
        let rows = u32::try_from(lit.len() / ROW_BYTES).unwrap_or(1).max(1);
        let fit = Fit::new(lit.get(..ROW_BYTES).unwrap_or(lit));
        let texture = create_texture(device, rows);
        let tints = Self { texture, fit };
        tints.set_palette(queue, lit, filter, gamma);
        tints
    }

    /// Bound where nothing has true colors.
    pub(super) fn unused(device: &wgpu::Device) -> wgpu::Texture {
        create_texture(device, 1)
    }

    pub(super) const fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Follows the colors of another palette. Rows that only one of both has
    /// stay.
    pub(super) fn set_palette(
        &self,
        queue: &wgpu::Queue,
        lit: &[u8],
        filter: ColorBlindFilter,
        gamma: u8,
    ) {
        let lit = filter.apply(lit);
        let exponent = [image::gamma_exponent(gamma), 0.0, 0.0, 0.0];
        let mut size = self.texture.size();
        let texels: Vec<[f32; 4]> = lit
            .as_chunks::<ROW_BYTES>()
            .0
            .iter()
            .take(size.height as usize)
            .flat_map(|row| {
                let [red, green, blue] = self.fit.matrix(row);
                [red, green, blue, exponent]
            })
            .collect();
        size.height = u32::try_from(texels.len()).unwrap_or(0) / COLUMNS;
        queue.write_texture(
            self.texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(COLUMNS * 16),
                rows_per_image: None,
            },
            size,
        );
    }
}

/// Bytes of one colormap row.
const ROW_BYTES: usize = PALETTE_SIZE as usize * 4;

fn create_texture(device: &wgpu::Device, rows: u32) -> wgpu::Texture {
    device.create_texture(&gpu::texture_descriptor(
        "Redlink tints",
        [COLUMNS, rows],
        wgpu::TextureFormat::Rgba32Float,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    ))
}

/// A least-squares fit from the colors of a palette to those of a row.
struct Fit {
    colors: Vec<Vec3>,
    mean: Vec3,
    /// Inverse of how the colors vary together.
    inverse: Mat3,
}

impl Fit {
    /// Pulls the fit toward plain darkening, which decides where the palette
    /// has too few colors to tell.
    const PULL: f32 = 1.0e-4;

    fn new(plain: &[u8]) -> Self {
        let colors = colors(plain);
        let mean = average(&colors);
        let spread = covariance(&colors, mean, &colors, mean);
        let inverse =
            (spread + Mat3::from_diagonal(Vec3::splat(Self::PULL))).inverse();
        Self { colors, mean, inverse }
    }

    /// The factors of red, green and blue, and what is added, for each
    /// channel of the color under `row`.
    fn matrix(&self, row: &[u8]) -> [[f32; 4]; 3] {
        let lit = colors(row);
        let mean = average(&lit);
        let darkening =
            mean.dot(self.mean) / self.mean.length_squared().max(f32::EPSILON);
        let pull = Mat3::from_diagonal(Vec3::splat(Self::PULL * darkening));
        let together = covariance(&lit, mean, &self.colors, self.mean);
        let factors = (together + pull) * self.inverse;
        let added = mean - factors * self.mean;
        let [red, green, blue] =
            factors.transpose().to_cols_array_2d().map(Vec3::from_array);
        [
            red.extend(added.x).to_array(),
            green.extend(added.y).to_array(),
            blue.extend(added.z).to_array(),
        ]
    }
}

fn colors(row: &[u8]) -> Vec<Vec3> {
    let (texels, _) = row.as_chunks::<4>();
    let channel = |value: &u8| f32::from(*value) / 255.0;
    texels
        .iter()
        .map(|[red, green, blue, _]| {
            Vec3::new(channel(red), channel(green), channel(blue))
        })
        .collect()
}

fn average(colors: &[Vec3]) -> Vec3 {
    colors.iter().sum::<Vec3>() / colors.len().max(1) as f32
}

/// How the channels of `left`, the rows, vary with those of `right`.
fn covariance(
    left: &[Vec3],
    left_mean: Vec3,
    right: &[Vec3],
    right_mean: Vec3,
) -> Mat3 {
    let sum = left.iter().zip(right).fold(Mat3::ZERO, |sum, (left, right)| {
        let (left, right) = (*left - left_mean, *right - right_mean);
        sum + Mat3::from_cols(left * right.x, left * right.y, left * right.z)
    });
    sum * (left.len().max(1) as f32).recip()
}

#[cfg(test)]
mod tests;
