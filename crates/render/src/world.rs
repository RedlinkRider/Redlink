//! Depth-tested, palette-lit world sprites such as map decorations.

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, camera::rh};

use crate::{RenderError, WorldSprite, WorldSpriteImage};

/// The world-sprite shader with the shared fuzz functions.
fn world_shader(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Redlink world-sprite shader"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(include_str!("world.wgsl"), include_str!("fuzz.wgsl"))
                .into(),
        ),
    })
}

const ATLAS_WIDTH: u32 = 1024;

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
}

pub(super) struct WorldSprites {
    camera_layout: wgpu::BindGroupLayout,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    pipeline_with_ids: Option<wgpu::RenderPipeline>,
    material: Option<WorldMaterial>,
    sprite_buffer: Option<wgpu::Buffer>,
    sprite_count: u32,
    /// Sprites drawn lit, before the fuzz sprites in the instance buffer.
    opaque_count: u32,
    sprite_capacity: usize,
    gpu_sprites: Vec<GpuSprite>,
    /// The fuzz pipeline, when the surface can be copied.
    fuzz: Option<wgpu::RenderPipeline>,
}

struct WorldMaterial {
    _atlas: wgpu::Texture,
    palette: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    rects: Vec<[u32; 4]>,
    sizes: Vec<[u32; 2]>,
    offsets: Vec<[i32; 2]>,
}

impl WorldSprites {
    pub(super) fn clear(&mut self) {
        self.material = None;
        self.sprite_buffer = None;
        self.sprite_count = 0;
        self.opaque_count = 0;
        self.sprite_capacity = 0;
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
        self.fuzz.is_some() && self.opaque_count < self.sprite_count
    }

    /// Draws the fuzz sprites over the scene copy bound by `copy`, tested
    /// against the scene's depth without writing it.
    pub(super) fn draw_fuzz(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: (&wgpu::TextureView, &wgpu::TextureView),
        viewport: (u32, u32, u32, u32),
        copy: &wgpu::BindGroup,
    ) {
        let (Some(material), Some(buffer), Some(pipeline)) =
            (&self.material, &self.sprite_buffer, &self.fuzz)
        else {
            return;
        };
        let (view, depth) = targets;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Redlink fuzz pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(
                wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                },
            ),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let (x, y, width, height) = viewport;
        pass.set_viewport(
            x as f32,
            y as f32,
            width as f32,
            height as f32,
            0.0,
            1.0,
        );
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_bind_group(1, &material.bind_group, &[]);
        pass.set_bind_group(2, copy, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..6, self.opaque_count..self.sprite_count);
    }

    pub(super) fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        supports_surface_ids: bool,
    ) -> Self {
        let camera_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Redlink world-sprite camera layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX
                        .union(wgpu::ShaderStages::FRAGMENT),
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Redlink world-sprite camera"),
            size: std::mem::size_of::<Camera>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Redlink world-sprite camera bindings"),
                layout: &camera_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                }],
            });
        let material_entries =
            [1, 2].map(|binding| wgpu::BindGroupLayoutEntry {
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
            });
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
        let pipeline =
            create_pipeline(device, &shader, &layout, surface_format, false);
        let pipeline_with_ids = supports_surface_ids.then(|| {
            create_pipeline(device, &shader, &layout, surface_format, true)
        });
        Self {
            camera_layout,
            camera_buffer,
            camera_bind_group,
            material_layout,
            pipeline,
            pipeline_with_ids,
            material: None,
            sprite_buffer: None,
            sprite_count: 0,
            opaque_count: 0,
            sprite_capacity: 0,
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
        self.pipeline =
            create_pipeline(device, &shader, &layout, surface_format, false);
        self.pipeline_with_ids = supports_surface_ids.then(|| {
            create_pipeline(device, &shader, &layout, surface_format, true)
        });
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

    pub(super) fn set_images(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        images: &[WorldSpriteImage<'_>],
        colormap: &[u8],
        colormap_rows: u32,
    ) -> Result<(), RenderError> {
        if images.is_empty() {
            self.material = None;
            self.sprite_count = 0;
            return Ok(());
        }
        if colormap_rows < 32
            || colormap.len() != 256 * colormap_rows as usize * 4
        {
            return Err(RenderError::InvalidWorldSpriteImage);
        }
        for image in images {
            let expected = (image.width as usize)
                .checked_mul(image.height as usize)
                .and_then(|pixels| pixels.checked_mul(2));
            if image.width == 0
                || image.height == 0
                || expected != Some(image.texels.len())
            {
                return Err(RenderError::InvalidWorldSpriteImage);
            }
        }
        let maximum = device.limits().max_texture_dimension_2d;
        let Some((rects, atlas_size)) = pack(images, maximum) else {
            return Err(RenderError::WorldSpriteAtlasTooLarge);
        };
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
        let atlas = upload_texture(
            device,
            queue,
            "Redlink world-sprite atlas",
            atlas_size,
            wgpu::TextureFormat::Rg8Unorm,
            &texels,
            2,
        );
        let palette_texture = upload_texture(
            device,
            queue,
            "Redlink world-sprite lit palette",
            [256, colormap_rows],
            wgpu::TextureFormat::Rgba8Unorm,
            colormap,
            4,
        );
        let atlas_view =
            atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let palette_view = palette_texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Redlink world-sprite textures"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&palette_view),
                },
            ],
        });
        self.material = Some(WorldMaterial {
            _atlas: atlas,
            palette: palette_texture,
            bind_group,
            rects,
            sizes: images
                .iter()
                .map(|image| [image.width, image.height])
                .collect(),
            offsets: images.iter().map(|image| image.offset).collect(),
        });
        self.sprite_count = 0;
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
                self.sprite_count = 0;
                return Ok(());
            }
            return Err(RenderError::InvalidWorldSprite);
        };
        self.gpu_sprites.clear();
        self.gpu_sprites.reserve(sprites.len());
        let fuzz = self.fuzz.is_some();
        let lit = sprites.iter().filter(|sprite| !(fuzz && sprite.fuzz));
        let fuzzy = sprites.iter().filter(|sprite| fuzz && sprite.fuzz);
        let opaque_count = sprites.len() - fuzzy.clone().count();
        for sprite in lit.chain(fuzzy) {
            let image = usize::try_from(sprite.image)
                .ok()
                .filter(|image| *image < material.rects.len())
                .ok_or(RenderError::InvalidWorldSprite)?;
            if !sprite.position.iter().all(|value| value.is_finite()) {
                return Err(RenderError::InvalidWorldSprite);
            }
            let rect = material
                .rects
                .get(image)
                .copied()
                .ok_or(RenderError::InvalidWorldSprite)?;
            let size = material
                .sizes
                .get(image)
                .copied()
                .ok_or(RenderError::InvalidWorldSprite)?;
            let offset = material
                .offsets
                .get(image)
                .copied()
                .ok_or(RenderError::InvalidWorldSprite)?;
            self.gpu_sprites.push(GpuSprite {
                position: sprite.position,
                rect,
                size,
                offset,
                light_level: sprite.light_level,
            });
        }
        if self.gpu_sprites.len() > self.sprite_capacity {
            let capacity = self.gpu_sprites.len().next_power_of_two();
            self.sprite_buffer =
                Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Redlink world-sprite instances"),
                    size: (capacity * std::mem::size_of::<GpuSprite>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX
                        | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.sprite_capacity = capacity;
        }
        if let Some(buffer) = &self.sprite_buffer
            && !self.gpu_sprites.is_empty()
        {
            queue.write_buffer(
                buffer,
                0,
                bytemuck::cast_slice(&self.gpu_sprites),
            );
        }
        self.sprite_count = u32::try_from(self.gpu_sprites.len())
            .map_err(|_| RenderError::InvalidWorldSprite)?;
        self.opaque_count = u32::try_from(opaque_count)
            .map_err(|_| RenderError::InvalidWorldSprite)?;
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
        let projection = crate::scene::perspective(tangents);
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
            (&self.material, &self.sprite_buffer)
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
) -> wgpu::RenderPipeline {
    let color = Some(wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    });
    let with_ids = [
        color.clone(),
        Some(wgpu::ColorTargetState {
            format: crate::visibility::ID_FORMAT,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        }),
    ];
    let targets: &[Option<wgpu::ColorTargetState>] =
        if surface_ids { &with_ids } else { std::slice::from_ref(&color) };
    let fragment =
        if surface_ids { "fragment_with_surface" } else { "fragment_main" };
    sprite_pipeline(device, shader, layout, targets, (fragment, true))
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

fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    pixels: &[u8],
    channels: u32,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0] * channels),
            rows_per_image: Some(size[1]),
        },
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
    texture
}

fn pack(
    images: &[WorldSpriteImage<'_>],
    maximum: u32,
) -> Option<(Vec<[u32; 4]>, [u32; 2])> {
    let width = ATLAS_WIDTH.min(maximum);
    let mut x = 0_u32;
    let mut y = 0_u32;
    let mut row_height = 0_u32;
    let mut rects = Vec::with_capacity(images.len());
    for image in images {
        if image.width > width || image.height > maximum {
            return None;
        }
        if x + image.width > width {
            x = 0;
            y = y.checked_add(row_height)?;
            row_height = 0;
        }
        if y + image.height > maximum {
            return None;
        }
        rects.push([x, y, image.width, image.height]);
        x += image.width;
        row_height = row_height.max(image.height);
    }
    Some((rects, [width.max(1), (y + row_height).max(1)]))
}
