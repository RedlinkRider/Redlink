//! Depth-tested, palette-lit world sprites such as map decorations.

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, camera::rh};

use crate::gpu::{self, InstanceBuffer};
use crate::image::validate_texel_data;
use crate::screen::atlas;
use crate::tint::Tints;
use crate::view::PixelRect;
use crate::{RenderError, WorldSprite, WorldSpriteImage};

/// The world-sprite shader with the shared fuzz functions.
fn world_shader(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Redlink world-sprite shader"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(
                include_str!("world.wgsl"),
                include_str!("fuzz.wgsl"),
                include_str!("tint.wgsl"),
            )
            .into(),
        ),
    })
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Camera {
    view_projection: [[f32; 4]; 4],
    position: [f32; 4],
    right: [f32; 4],
    forward: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuSprite {
    position: [f32; 3],
    rect: [u32; 4],
    size: [u32; 2],
    offset: [i32; 2],
    light_level: i32,
    floor_height: f32,
    colormap: u32,
    shares: [f32; 2],
}

pub(super) struct WorldSprites {
    camera_layout: wgpu::BindGroupLayout,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    pipeline_with_ids: Option<wgpu::RenderPipeline>,
    /// Blends translucent sprites over the finished scene, without writing
    /// depth or surface IDs: what is behind them stays in sight.
    translucent: wgpu::RenderPipeline,
    translucent_with_ids: Option<wgpu::RenderPipeline>,
    material: Option<WorldMaterial>,
    sprites: InstanceBuffer,
    /// Solid sprites, which come first in the instance buffer.
    opaque_count: u32,
    /// Where the translucent sprites after them end; fuzz sprites follow.
    translucent_end: u32,
    gpu_sprites: Vec<GpuSprite>,
    /// The fuzz pipeline, when the surface can be copied.
    fuzz: Option<wgpu::RenderPipeline>,
}

struct WorldMaterial {
    _atlas: wgpu::Texture,
    palette: wgpu::Texture,
    /// Light on true colors, if an image has any.
    tints: Option<Tints>,
    bind_group: wgpu::BindGroup,
    images: Vec<AtlasImage>,
}

/// Where an image lies in the atlas and how it is placed.
struct AtlasImage {
    rect: [u32; 4],
    size: [u32; 2],
    offset: [i32; 2],
}

impl WorldSprites {
    pub(super) fn clear(&mut self) {
        self.material = None;
        self.sprites = sprite_buffer();
        self.opaque_count = 0;
        self.gpu_sprites.clear();
    }

    /// Draws shadow sprites as fuzz over the scene copy bound with
    /// `copy_layout`; without one they are drawn lit.
    pub(super) fn set_fuzz(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        copy_layout: Option<&wgpu::BindGroupLayout>,
    ) {
        self.fuzz = copy_layout.map(|copy_layout| {
            let layout = device.create_pipeline_layout(
                &wgpu::PipelineLayoutDescriptor {
                    label: Some("Redlink world fuzz pipeline layout"),
                    bind_group_layouts: &[
                        Some(&self.camera_layout),
                        Some(&self.material_layout),
                        Some(copy_layout),
                    ],
                    immediate_size: 0,
                },
            );
            create_fuzz_pipeline(device, &world_shader(device), &layout, format)
        });
    }

    pub(super) const fn has_fuzz(&self) -> bool {
        self.fuzz.is_some() && self.translucent_end < self.sprites.count()
    }

    /// Draws the fuzz sprites over the scene copy bound by `copy`, tested
    /// against the scene's depth without writing it.
    pub(super) fn draw_fuzz(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        viewport: PixelRect,
        copy: &wgpu::BindGroup,
    ) {
        let (Some(material), Some(buffer), Some(pipeline)) =
            (&self.material, self.sprites.buffer(), &self.fuzz)
        else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Redlink fuzz pass"),
            color_attachments: &[Some(gpu::color_attachment(
                view,
                wgpu::LoadOp::Load,
            ))],
            depth_stencil_attachment: Some(gpu::depth_attachment(
                depth,
                wgpu::LoadOp::Load,
            )),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        viewport.set_viewport(&mut pass);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_bind_group(1, &material.bind_group, &[]);
        pass.set_bind_group(2, copy, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..6, self.translucent_end..self.sprites.count());
    }

    pub(super) fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        supports_surface_ids: bool,
    ) -> Self {
        let camera_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink world-sprite camera layout"),
                entries: &[gpu::uniform_entry(
                    0,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                )],
            });
        let camera_buffer = gpu::uniform_buffer(
            device,
            "Redlink world-sprite camera",
            std::mem::size_of::<Camera>(),
        );
        let camera_bind_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Redlink world-sprite camera bindings"),
                layout: &camera_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                }],
            });
        let material_entries = [1, 2, 3, 4].map(gpu::texture_entry);
        let material_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink world-sprite material layout"),
                entries: &material_entries,
            });
        let shader = world_shader(device);
        let layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Redlink world-sprite pipeline layout"),
                bind_group_layouts: &[
                    Some(&camera_layout),
                    Some(&material_layout),
                ],
                immediate_size: 0,
            });
        let create = |ids, translucent| {
            create_pipeline(
                device,
                &shader,
                &layout,
                surface_format,
                ids,
                translucent,
            )
        };
        Self {
            camera_layout,
            camera_buffer,
            camera_bind_group,
            material_layout,
            pipeline: create(false, false),
            pipeline_with_ids: supports_surface_ids
                .then(|| create(true, false)),
            translucent: create(false, true),
            translucent_with_ids: supports_surface_ids
                .then(|| create(true, true)),
            material: None,
            sprites: sprite_buffer(),
            opaque_count: 0,
            translucent_end: 0,
            gpu_sprites: Vec::new(),
            fuzz: None,
        }
    }

    pub(super) fn set_surface_format(
        &mut self,
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        supports_surface_ids: bool,
    ) {
        let shader = world_shader(device);
        let layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Redlink world-sprite pipeline layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&self.material_layout),
                ],
                immediate_size: 0,
            });
        let create = |ids, translucent| {
            create_pipeline(
                device,
                &shader,
                &layout,
                surface_format,
                ids,
                translucent,
            )
        };
        self.pipeline = create(false, false);
        self.pipeline_with_ids =
            supports_surface_ids.then(|| create(true, false));
        self.translucent = create(false, true);
        self.translucent_with_ids =
            supports_surface_ids.then(|| create(true, true));
    }

    /// Rewrites the lit palette with another PLAYPAL palette's rows.
    pub(super) fn set_palette(
        &self,
        queue: &wgpu::Queue,
        colormap: &[u8],
    ) -> Result<(), RenderError> {
        self.material.as_ref().map_or(Ok(()), |material| {
            crate::image::rewrite_palette_rows(
                queue,
                &material.palette,
                colormap,
            )
        })
    }

    pub(super) fn tints(&self) -> Option<&Tints> {
        self.material.as_ref()?.tints.as_ref()
    }

    pub(super) fn set_images(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        images: &[WorldSpriteImage<'_>],
        colormap: &[u8],
        colormap_rows: u32,
        tints: Option<Tints>,
    ) -> Result<(), RenderError> {
        if images.is_empty() {
            self.material = None;
            self.sprites.empty();
            return Ok(());
        }
        if colormap_rows < 32
            || colormap.len() != 256 * colormap_rows as usize * 4
        {
            return Err(RenderError::InvalidWorldSpriteImage);
        }
        for image in images {
            validate_texel_data(
                image.width,
                image.height,
                2,
                image.texels.len(),
            )
            .and_then(|()| {
                image.colors.map_or(Ok(()), |colors| {
                    let bytes = colors.as_flattened().len();
                    validate_texel_data(image.width, image.height, 4, bytes)
                })
            })
            .map_err(|_| RenderError::InvalidWorldSpriteImage)?;
        }
        let maximum = device.limits().max_texture_dimension_2d;
        let sizes: Vec<_> =
            images.iter().map(|image| [image.width, image.height]).collect();
        let Some((rects, atlas_size)) = atlas::pack(&sizes, maximum) else {
            return Err(RenderError::WorldSpriteAtlasTooLarge);
        };
        let texels = atlas::fill::<2>(
            atlas_size,
            rects.iter().zip(images.iter().map(|image| image.texels)),
        );
        let texture = gpu::upload_texture(
            device,
            queue,
            "Redlink world-sprite atlas",
            atlas_size,
            wgpu::TextureFormat::Rg8Unorm,
            &texels,
        );
        let palette_texture = gpu::upload_texture(
            device,
            queue,
            "Redlink world-sprite lit palette",
            [256, colormap_rows],
            wgpu::TextureFormat::Rgba8UnormSrgb,
            colormap,
        );
        let colors = atlas::upload_colors(
            device,
            queue,
            atlas_size,
            rects.iter().zip(images.iter().map(|image| image.colors)),
        );
        let unused = Tints::unused(device);
        let views = [
            &texture,
            &palette_texture,
            colors.as_ref().unwrap_or(&unused),
            tints.as_ref().map_or(&unused, Tints::texture),
        ]
        .map(|texture| {
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        });
        let entries: Vec<_> = (1..)
            .zip(&views)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink world-sprite textures"),
            layout: &self.material_layout,
            entries: &entries,
        });
        self.material = Some(WorldMaterial {
            _atlas: texture,
            palette: palette_texture,
            tints,
            bind_group,
            images: rects
                .into_iter()
                .zip(images)
                .map(|(rect, image)| AtlasImage {
                    rect,
                    size: [image.width, image.height],
                    offset: image.offset,
                })
                .collect(),
        });
        self.sprites.empty();
        Ok(())
    }

    pub(super) fn set_sprites(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sprites: &[WorldSprite],
    ) -> Result<(), RenderError> {
        let Some(material) = &self.material else {
            if sprites.is_empty() {
                self.sprites.empty();
                return Ok(());
            }
            return Err(RenderError::InvalidWorldSprite);
        };
        self.gpu_sprites.clear();
        self.gpu_sprites.reserve(sprites.len());
        let fuzz = self.fuzz.is_some();
        let group = |sprite: &WorldSprite| match sprite.translucency {
            _ if sprite.fuzz => usize::from(fuzz) * 2,
            Some(_) => 1,
            None => 0,
        };
        let of_group = |wanted| {
            sprites.iter().filter(move |&sprite| group(sprite) == wanted)
        };
        let opaque_count = of_group(0).count();
        let translucent_end = opaque_count + of_group(1).count();
        for sprite in of_group(0).chain(of_group(1)).chain(of_group(2)) {
            let image = usize::try_from(sprite.image)
                .ok()
                .and_then(|image| material.images.get(image))
                .ok_or(RenderError::InvalidWorldSprite)?;
            if !sprite.position.iter().all(|value| value.is_finite())
                || !sprite.floor_height.is_finite()
            {
                return Err(RenderError::InvalidWorldSprite);
            }
            self.gpu_sprites.push(GpuSprite {
                position: sprite.position,
                rect: image.rect,
                size: image.size,
                offset: image.offset,
                light_level: sprite.light_level,
                floor_height: sprite.floor_height,
                colormap: sprite.colormap,
                shares: sprite
                    .translucency
                    .map_or([1.0, 0.0], |it| [it.front, it.back]),
            });
        }
        self.sprites
            .write(device, queue, &self.gpu_sprites)
            .map_err(|_| RenderError::InvalidWorldSprite)?;
        [self.opaque_count, self.translucent_end] =
            [opaque_count, translucent_end].map(|count| count as u32);
        Ok(())
    }

    pub(super) fn update_camera(
        &self,
        queue: &wgpu::Queue,
        position: [f32; 3],
        forward: [f32; 3],
        extra_light: i32,
        fixed_colormap: Option<u32>,
        tangents: [f32; 2],
    ) -> Result<(), RenderError> {
        let position = Vec3::from_array(position);
        let forward = Vec3::from_array(forward);
        if !position.is_finite()
            || !forward.is_finite()
            || forward.length_squared() == 0.0
        {
            return Err(RenderError::InvalidCamera);
        }
        let forward = forward.normalize();
        let projection = crate::view::perspective(tangents);
        let view = rh::view::look_to_mat4(position, forward, Vec3::Y);
        let right = Vec3::new(-forward.z, 0.0, forward.x)
            .try_normalize()
            .unwrap_or(Vec3::Z);
        let camera = Camera {
            view_projection: (projection * view).to_cols_array_2d(),
            position: position.extend(extra_light as f32).to_array(),
            right: right
                .extend(fixed_colormap.map_or(-1.0, |row| row as f32))
                .to_array(),
            forward: forward.extend(0.0).to_array(),
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera));
        Ok(())
    }

    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        surface_ids: bool,
    ) {
        let (Some(material), Some(buffer)) =
            (&self.material, self.sprites.buffer())
        else {
            return;
        };
        if self.opaque_count == 0 {
            return;
        }
        pass.set_pipeline(
            self.pipeline_with_ids
                .as_ref()
                .filter(|_| surface_ids)
                .unwrap_or(&self.pipeline),
        );
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_bind_group(1, &material.bind_group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..6, 0..self.opaque_count);
    }

    /// Where the translucent sprites are on the map, in their own order.
    pub(super) fn translucent_points(
        &self,
    ) -> impl ExactSizeIterator<Item = [f32; 2]> {
        let [start, end] =
            [self.opaque_count, self.translucent_end].map(|it| it as usize);
        let sprites = self.gpu_sprites.get(start..end).unwrap_or_default();
        sprites.iter().map(|sprite| {
            let [x, _, z] = sprite.position;
            [x, -z]
        })
    }

    /// Blends one of the translucent sprites, by its place among them, over
    /// what `pass` has drawn.
    pub(super) fn draw_translucent(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        surface_ids: bool,
        index: usize,
    ) {
        let (Some(material), Some(buffer)) =
            (&self.material, self.sprites.buffer())
        else {
            return;
        };
        let pipeline =
            self.translucent_with_ids.as_ref().filter(|_| surface_ids);
        pass.set_pipeline(pipeline.unwrap_or(&self.translucent));
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_bind_group(1, &material.bind_group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        let instance = self.opaque_count + index as u32;
        pass.draw(0..6, instance..instance + 1);
    }
}

const fn sprite_buffer() -> InstanceBuffer {
    InstanceBuffer::new("Redlink world-sprite instances")
}

/// The fuzz pipeline: tested against the scene's depth without writing it,
/// replacing the colour with the shifted, darkened copy.
fn create_fuzz_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let target = Some(wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    });
    sprite_pipeline(
        device,
        shader,
        layout,
        std::slice::from_ref(&target),
        ("fragment_fuzz", false),
    )
}

fn create_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    surface_ids: bool,
    translucent: bool,
) -> wgpu::RenderPipeline {
    let color = Some(wgpu::ColorTargetState {
        format,
        blend: Some(if translucent {
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING
        } else {
            wgpu::BlendState::ALPHA_BLENDING
        }),
        write_mask: wgpu::ColorWrites::ALL,
    });
    let with_ids = [
        color.clone(),
        Some(wgpu::ColorTargetState {
            format: crate::visibility::ID_FORMAT,
            blend: None,
            write_mask: if translucent {
                wgpu::ColorWrites::empty()
            } else {
                wgpu::ColorWrites::ALL
            },
        }),
    ];
    let targets: &[Option<wgpu::ColorTargetState>] =
        if surface_ids { &with_ids } else { std::slice::from_ref(&color) };
    let fragment = match (translucent, surface_ids) {
        (true, _) => "fragment_translucent",
        (false, true) => "fragment_with_surface",
        (false, false) => "fragment_main",
    };
    sprite_pipeline(device, shader, layout, targets, (fragment, !translucent))
}

/// A world-sprite pipeline with the given fragment entry point and whether
/// it writes depth.
fn sprite_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    targets: &[Option<wgpu::ColorTargetState>],
    (fragment, depth_write): (&str, bool),
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink world-sprite pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuSprite>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32x4,
                        offset: 12,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32x2,
                        offset: 28,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Sint32x2,
                        offset: 36,
                        shader_location: 3,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Sint32,
                        offset: 44,
                        shader_location: 4,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 48,
                        shader_location: 5,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 52,
                        shader_location: 6,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 56,
                        shader_location: 7,
                    },
                ],
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}
