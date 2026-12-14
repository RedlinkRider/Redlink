//! The copy of the scene that fuzz samples: shadow sprites, such as the
//! spectre and an invisible player's weapon, drawn as a darkened and
//! shifted copy of what is behind them. Source: `R_DrawFuzzColumn`.

use bytemuck::{Pod, Zeroable};

use crate::gpu;

/// The darkening of the copy: colormap 6 of 32, as a factor of encoded
/// colour. Source: `colormaps[6*256]` in `R_DrawFuzzColumn`.
const FUZZ_SHADE: f32 = 26.0 / 32.0;
/// Classic screen rows the scene height spans, for the size of a fuzz cell.
const CLASSIC_ROWS: f32 = 200.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FuzzUniform {
    /// Device pixels per classic pixel, the darkening factor, the level tic
    /// that moves the pattern, then padding.
    parameters: [f32; 4],
}

/// The copy of the scene and the parameters fuzz pipelines bind.
pub(super) struct SceneCopy {
    pub(super) layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    copy: Option<(wgpu::Texture, wgpu::BindGroup)>,
    shade: f32,
    level_tics: u32,
}

impl SceneCopy {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink fuzz layout"),
                entries: &[
                    gpu::texture_entry(0),
                    gpu::uniform_entry(1, wgpu::ShaderStages::FRAGMENT),
                ],
            });
        let uniform = gpu::uniform_buffer(
            device,
            "Redlink fuzz parameters",
            std::mem::size_of::<FuzzUniform>(),
        );
        Self {
            layout,
            uniform,
            copy: None,
            shade: shade(format),
            level_tics: 0,
        }
    }

    /// Follows a new surface format, whose copies differ.
    pub(super) fn set_format(&mut self, format: wgpu::TextureFormat) {
        self.shade = shade(format);
        self.copy = None;
    }

    pub(super) const fn set_level_tics(&mut self, level_tics: u32) {
        self.level_tics = level_tics;
    }

    /// Copies the frame drawn so far and binds the copy for fuzz to sample.
    pub(super) fn capture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
    ) {
        let size = frame.size();
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&FuzzUniform {
                parameters: [
                    (size.height as f32 / CLASSIC_ROWS).max(1.0),
                    self.shade,
                    self.level_tics as f32,
                    0.0,
                ],
            }),
        );
        if self.copy.as_ref().is_some_and(|(copy, _)| copy.size() != size) {
            self.copy = None;
        }
        let (copy, _) = self.copy.get_or_insert_with(|| {
            let copy = device.create_texture(&gpu::texture_descriptor(
                "Redlink fuzz scene copy",
                [size.width, size.height],
                frame.format(),
                wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
            ));
            let view =
                copy.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group =
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Redlink fuzz bindings"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.uniform.as_entire_binding(),
                        },
                    ],
                });
            (copy, bind_group)
        });
        encoder.copy_texture_to_texture(
            frame.as_image_copy(),
            copy.as_image_copy(),
            size,
        );
    }

    /// The copy and parameters bound for the fuzz pipeline.
    pub(super) fn bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.copy.as_ref().map(|(_, bind_group)| bind_group)
    }
}

/// The darkening as a factor of stored colour: an sRGB target stores colours
/// decoded, so the encoded factor goes through the transfer curve.
fn shade(format: wgpu::TextureFormat) -> f32 {
    if format.is_srgb() { FUZZ_SHADE.powf(2.2) } else { FUZZ_SHADE }
}
