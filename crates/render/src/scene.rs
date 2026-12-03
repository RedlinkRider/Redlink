use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh};
use wgpu::util::DeviceExt;

use culling::SceneCulling;

use crate::visibility::{ID_FORMAT, NO_SURFACE, surface_words};
use crate::{
    HeightLimit, LIGHT_ROWS, MaskedEdge, PALETTE_SIZE, RenderError, SceneBatch,
    SceneColormap, SceneMaterial, SceneUpload, SceneVertex, SurfaceKind,
};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// Marks a vertex without a texture anchor; must match `scene.wgsl`.
const NO_PLANE: u32 = u32::MAX;
const LIMIT_NONE: u32 = 0;
const LIMIT_AT_MOST: u32 = 1;
const LIMIT_AT_LEAST: u32 = 2;
/// First of four masked-edge modes: add 1 when placed from the floor and
/// 2 for the bottom edge. Must match `scene.wgsl`.
const MODE_MASKED: u32 = 4;
/// Surface codes; must match `scene.wgsl`.
const SURFACE_WALL: u32 = 0;
const SURFACE_DARK_WALL: u32 = 1;
const SURFACE_BRIGHT_WALL: u32 = 2;
const SURFACE_PLANE: u32 = 3;
const SURFACE_SKY: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct GpuVertex {
    position: [f32; 3],
    uv: [f32; 2],
    /// Height plane, limit plane, limit mode, anchor plane.
    planes: [u32; 4],
    /// Anchor offset and reciprocal texture height.
    anchor: [f32; 2],
    /// Light sector and surface code.
    shade: [u32; 2],
    /// Opaque surface ID, or `NO_SURFACE`.
    surface_id: u32,
}

/// Colormap row classic Doom draws a surface with: 0 is the brightest of
/// [`LIGHT_ROWS`]. This is the reference for `colormap_row` in the shader.
///
/// `depth` is the distance along the view direction in map units. Classic
/// rendering turns a sector light level into one of 16 light steps, each
/// starting four rows darker than the next, and brightens nearby surfaces.
/// A wall brightens by half its projection scale index (`2560 / depth`,
/// at most 47); a plane by half of `160 / (band + 1)`, where a band is 16
/// map units of depth, at most 127 bands. Both are the classic lookup
/// tables for an unscaled 320-pixel-wide view, so shading does not depend
/// on the window size or field of view.
#[must_use]
pub fn classic_colormap_row(
    light_level: i32,
    surface: SurfaceKind,
    depth: f32,
) -> u32 {
    let contrast = match surface {
        SurfaceKind::Sky => return 0,
        SurfaceKind::DarkWall => -1,
        SurfaceKind::BrightWall => 1,
        SurfaceKind::Wall | SurfaceKind::Plane => 0,
    };
    let step = ((light_level >> 4).saturating_add(contrast)).clamp(0, 15);
    let start = (15 - step) * 4;
    let fade = if surface == SurfaceKind::Plane {
        let band = ((depth.max(0.0) / 16.0) as i32).min(127);
        (160 / (band + 1)) / 2
    } else {
        ((2560.0 / depth.max(1.0)) as i32).min(47) / 2
    };
    u32::try_from((start - fade).clamp(0, 31)).unwrap_or(0)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
    /// World-space eye position, then the sky rows per unit of view slope.
    position: [f32; 4],
    /// Unit view direction projected on the ground, in the first and third
    /// components; the others are unused.
    forward: [f32; 4],
}

/// Sky texel `[column, row]` classic Doom shows along a world-space
/// direction (map X, height, negative map Y), before mirroring at the
/// sky's edges (see [`sky_texture_row`]). This is the reference for
/// `sky_column` and `sky_row` in the shader.
///
/// `forward` is the unit view direction projected on the ground, as map X
/// and negative map Y.
///
/// The classic sky is a backdrop, not geometry: its column depends only on
/// the view angle and its row only on the screen row. 1024 columns span a
/// full turn, counted counterclockwise from map east, so a 256-wide
/// texture repeats four times and appears mirrored, as in the original.
/// Row 100 lies on the horizon and row 0 on the top edge of a level view
/// of [`SKY_REFERENCE_FOV_DEGREES`], as in the classic full-height view. A
/// screen row of a level view is a constant slope against depth along
/// `forward`, not against distance, so rows advance by
/// [`sky_rows_per_slope`] per unit of that slope and are straight across
/// the screen.
#[must_use]
pub fn classic_sky_texel(direction: [f32; 3], forward: [f32; 2]) -> [f32; 2] {
    let [x, _, z] = direction;
    let column = (-z).atan2(x) * (1024.0 / std::f32::consts::TAU);
    [column, sky_row(direction, forward)]
}

/// Texture row shown at sky `row`, for a sky spanning texture rows
/// `edges[0]` to just before `edges[1]` (see [`sky_edges`]). This is the
/// reference for `sky_texture_row` in the shader.
///
/// The original could not look past the sky's edges. Beyond them the
/// texture continues mirrored, and fades into the edge's cap colour (see
/// [`sky_cap_weight`]) before the mirrored copy reaches the far edge.
#[must_use]
pub fn sky_texture_row(row: f32, edges: [f32; 2]) -> f32 {
    let [top, bottom] = edges;
    let mirrored = if row < top {
        2.0 * top - row
    } else if row >= bottom {
        2.0 * bottom - row
    } else {
        row
    };
    mirrored.clamp(top, (bottom - 0.5).max(top))
}

/// Texture rows inside each edge of the sky at which it starts fading into
/// that edge's cap colour; must match `SKY_CAP_FADE_START` in
/// `scene.wgsl`.
pub const SKY_CAP_FADE_START: f32 = 32.0;
/// Rows over which the sky fades into a cap colour, from
/// [`SKY_CAP_FADE_START`] inside an edge out past it; must match
/// `SKY_CAP_FADE_ROWS` in `scene.wgsl`.
pub const SKY_CAP_FADE_ROWS: f32 = 64.0;

/// Weight of an edge's cap colour at sky `row`, for a sky spanning texture
/// rows `edges[0]` to just before `edges[1]`. This is the reference for
/// `sky_cap_weight` in the shader.
///
/// The weight is 0 farther than [`SKY_CAP_FADE_START`] rows inside both
/// edges and rises smoothly to 1 over [`SKY_CAP_FADE_ROWS`] rows toward
/// and past the nearer edge. The fade is centred on the edge so that the
/// mirrored rows beyond it are already half cap and do not show as a
/// reflection of the texture. Rows advance without bound toward the zenith
/// and the nadir, so without the caps a view pitched far up or down would
/// show the texture repeated in ever thinner bands.
#[must_use]
pub fn sky_cap_weight(row: f32, edges: [f32; 2]) -> f32 {
    let past = (edges[0] - row).max(row - edges[1]);
    let t = ((past + SKY_CAP_FADE_START) / SKY_CAP_FADE_ROWS).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Sky row along a direction before mirroring: negative above row 0.
fn sky_row(direction: [f32; 3], forward: [f32; 2]) -> f32 {
    let [x, y, z] = direction;
    let length = (x * x + y * y + z * z).sqrt();
    let depth = (x * forward[0] + z * forward[1]).max(0.001 * length);
    100.0 - sky_rows_per_slope() * y / depth
}

/// The sky's edges in its texture: the first row with any covered texel
/// and one past the last. A sky patch can be shorter than its texture, as
/// Doom's `SKY1` is, leaving transparent rows that are no part of the sky.
/// A texture with nothing covered spans its whole height.
fn sky_edges(material: &SceneMaterial<'_>) -> [u32; 2] {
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

/// Cap colours of a sky drawn with `material`, top then bottom: the average
/// linear colour of the covered texels in the rows at its edges (see
/// [`sky_edges`]) at full brightness, black for a row with none. The fourth
/// component is the edge itself: the top row, and one past the bottom row.
/// `lit_row` is the brightest colormap row, RGBA8 sRGB.
fn sky_cap_colors(
    material: &SceneMaterial<'_>,
    lit_row: &[u8],
) -> [[f32; 4]; 2] {
    let [top, bottom] = sky_edges(material);
    let width = material.width as usize * 2;
    [(top, top), (bottom.saturating_sub(1), bottom)].map(|(row, edge)| {
        let start = row as usize * width;
        let row = material.texels.get(start..start + width).unwrap_or(&[]);
        let [red, green, blue] = average_color(row, lit_row);
        [red, green, blue, edge as f32]
    })
}

/// Average linear colour of the covered texels of one texture row.
fn average_color(row: &[u8], lit_row: &[u8]) -> [f32; 3] {
    let mut sum = [0.0_f32; 3];
    let mut covered = 0_u32;
    for [index, coverage] in row.as_chunks::<2>().0 {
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

/// Vertical field of view of the scene camera.
const VERTICAL_FOV_DEGREES: f32 = 75.0;

/// Vertical field of view the classic sky is calibrated to: its 100 rows
/// between the horizon and the top edge of a level view fill this view.
///
/// It is fixed, not the camera's field of view, because the sky is fixed to
/// the world: a wider or narrower view shows more or less of the same sky
/// rather than rescaling it.
const SKY_REFERENCE_FOV_DEGREES: f32 = 75.0;

/// Sky rows per unit of view slope: 100 rows between the horizon and the
/// top edge of the reference view.
fn sky_rows_per_slope() -> f32 {
    100.0 / (SKY_REFERENCE_FOV_DEGREES / 2.0).to_radians().tan()
}

pub(super) struct UploadedScene {
    pub(super) vertex_buffer: wgpu::Buffer,
    pub(super) index_buffer: wgpu::Buffer,
    pub(super) materials: Vec<UploadedMaterial>,
    pub(super) batches: Vec<SceneBatch>,
    /// Material each batch is currently drawn with, by batch index.
    pub(super) batch_materials: Vec<usize>,
    culling: SceneCulling,
    camera_buffer: wgpu::Buffer,
    plane_buffer: wgpu::Buffer,
    plane_count: usize,
    light_buffer: wgpu::Buffer,
    light_count: usize,
    _colormap: wgpu::Texture,
    pub(super) camera_bind_group: wgpu::BindGroup,
    /// Bitset words covering the largest surface ID; zero without IDs.
    pub(super) surface_words: u32,
}

pub(super) struct UploadedMaterial {
    _texture: wgpu::Texture,
    _sky_cap: wgpu::Buffer,
    pub(super) bind_group: wgpu::BindGroup,
    /// Whether some texels are transparent, so drawing must discard them.
    masked: bool,
}

impl UploadedScene {
    /// Draws the parts of every batch that may be in view with its current
    /// material: opaque materials first, then masked ones, each with its
    /// pipeline.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &ScenePipelines,
    ) {
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(
            self.index_buffer.slice(..),
            wgpu::IndexFormat::Uint32,
        );
        for (masked, pipeline) in
            [(false, &pipelines.opaque), (true, &pipelines.masked)]
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            for (index, (batch, material)) in
                self.batches.iter().zip(&self.batch_materials).enumerate()
            {
                let Some(material) = self
                    .materials
                    .get(*material)
                    .filter(|material| material.masked == masked)
                else {
                    continue;
                };
                let mut bound = false;
                self.culling.visible_ranges(index, batch, |range| {
                    if !bound {
                        pass.set_bind_group(1, &material.bind_group, &[]);
                        bound = true;
                    }
                    pass.draw_indexed(range, 0, 0..1);
                });
            }
        }
    }

    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_layout: &wgpu::BindGroupLayout,
        material_layout: &wgpu::BindGroupLayout,
        data: SceneUpload<'_>,
    ) -> Result<Self, RenderError> {
        let SceneUpload {
            vertices,
            indices,
            materials,
            batches,
            clusters,
            plane_heights,
            sector_lights,
            colormap,
        } = data;
        if vertices.is_empty()
            || indices.is_empty()
            || !indices.len().is_multiple_of(3)
            || materials.is_empty()
            || batches.is_empty()
        {
            return Err(RenderError::EmptyScene);
        }
        if let Some(index) = indices.iter().copied().find(|index| {
            usize::try_from(*index)
                .map_or(true, |index| index >= vertices.len())
        }) {
            return Err(RenderError::InvalidSceneIndex {
                index,
                vertices: vertices.len(),
            });
        }
        validate_plane_heights(plane_heights, plane_heights.len())?;
        let surface_words =
            surface_words(vertices.iter().map(|vertex| vertex.surface_id))?;
        let max_bytes = device.limits().max_storage_buffer_binding_size;
        if u64::from(surface_words) * 4 > max_bytes {
            return Err(RenderError::TooManySurfaces);
        }
        let vertices = vertices
            .iter()
            .map(|vertex| {
                gpu_vertex(vertex, plane_heights.len(), sector_lights.len())
            })
            .collect::<Result<Vec<_>, _>>()?;
        if sector_lights.is_empty() {
            return Err(RenderError::SectorLightCount {
                expected: plane_heights.len() / 2,
                actual: 0,
            });
        }
        let light_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene sector lights"),
                contents: bytemuck::cast_slice(sector_lights),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST,
            });
        // Validated by the colormap upload to hold at least one full row.
        let lit_row = colormap
            .pixels
            .get(..PALETTE_SIZE as usize * 4)
            .unwrap_or_default();
        let colormap = upload_colormap(device, queue, colormap)?;
        let colormap_view =
            colormap.create_view(&wgpu::TextureViewDescriptor::default());
        let vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene indices"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let camera_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene camera"),
                contents: bytemuck::bytes_of(&CameraUniform {
                    view_projection: Mat4::IDENTITY.to_cols_array_2d(),
                    position: [0.0; 4],
                    forward: [1.0, 0.0, 0.0, 0.0],
                }),
                usage: wgpu::BufferUsages::UNIFORM
                    | wgpu::BufferUsages::COPY_DST,
            });
        let plane_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene plane heights"),
                contents: bytemuck::cast_slice(plane_heights),
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST,
            });
        let camera_bind_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Redlink scene camera bindings"),
                layout: camera_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: camera_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: plane_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: light_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(
                            &colormap_view,
                        ),
                    },
                ],
            });
        let materials = materials
            .iter()
            .map(|material| {
                upload_material(
                    device,
                    queue,
                    material_layout,
                    material,
                    lit_row,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        validate_batches(indices.len(), materials.len(), batches)?;
        let culling = SceneCulling::new(batches, clusters, plane_heights)?;
        Ok(Self {
            vertex_buffer,
            index_buffer,
            materials,
            batches: batches.to_vec(),
            batch_materials: batches
                .iter()
                .map(|batch| batch.material)
                .collect(),
            culling,
            camera_buffer,
            plane_buffer,
            plane_count: plane_heights.len(),
            light_buffer,
            light_count: sector_lights.len(),
            _colormap: colormap,
            camera_bind_group,
            surface_words,
        })
    }

    pub(super) fn update_plane_heights(
        &mut self,
        queue: &wgpu::Queue,
        plane_heights: &[f32],
    ) -> Result<(), RenderError> {
        validate_plane_heights(plane_heights, self.plane_count)?;
        self.culling.set_plane_heights(plane_heights);
        queue.write_buffer(
            &self.plane_buffer,
            0,
            bytemuck::cast_slice(plane_heights),
        );
        Ok(())
    }

    pub(super) fn update_batch_materials(
        &mut self,
        batch_materials: &[usize],
    ) -> Result<(), RenderError> {
        validate_batch_materials(
            self.materials.len(),
            self.batches.len(),
            batch_materials,
        )?;
        self.batch_materials.clear();
        self.batch_materials.extend_from_slice(batch_materials);
        Ok(())
    }

    pub(super) fn update_sector_lights(
        &self,
        queue: &wgpu::Queue,
        sector_lights: &[i32],
    ) -> Result<(), RenderError> {
        if sector_lights.len() != self.light_count {
            return Err(RenderError::SectorLightCount {
                expected: self.light_count,
                actual: sector_lights.len(),
            });
        }
        queue.write_buffer(
            &self.light_buffer,
            0,
            bytemuck::cast_slice(sector_lights),
        );
        Ok(())
    }

    pub(super) fn update_camera(
        &mut self,
        queue: &wgpu::Queue,
        position: [f32; 3],
        forward: [f32; 3],
        width: u32,
        height: u32,
    ) -> Result<(), RenderError> {
        let position = Vec3::from_array(position);
        let forward = Vec3::from_array(forward);
        if !position.is_finite()
            || !forward.is_finite()
            || forward.length_squared() == 0.0
        {
            return Err(RenderError::InvalidCamera);
        }
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let projection = rh::proj::directx::perspective(
            VERTICAL_FOV_DEGREES.to_radians(),
            aspect,
            1.0,
            32_768.0,
        );
        let view =
            rh::view::look_to_mat4(position, forward.normalize(), Vec3::Y);
        let view_projection = projection * view;
        self.culling.set_view_projection(view_projection);
        let uniform = CameraUniform {
            view_projection: view_projection.to_cols_array_2d(),
            position: position.extend(sky_rows_per_slope()).to_array(),
            forward: Vec3::new(forward.x, 0.0, forward.z)
                .try_normalize()
                .unwrap_or(Vec3::X)
                .extend(0.0)
                .to_array(),
        };
        queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::bytes_of(&uniform),
        );
        Ok(())
    }
}

fn upload_material(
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
            contents: bytemuck::cast_slice(&sky_cap_colors(material, lit_row)),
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
        masked: has_transparent_texels(material.texels),
    })
}

/// Uploads the lit palette the fragment shader resolves colours from.
fn upload_colormap(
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

fn validate_plane_heights(
    plane_heights: &[f32],
    expected: usize,
) -> Result<(), RenderError> {
    // Plane indices are u32, and NO_PLANE is reserved.
    let addressable = usize::try_from(NO_PLANE).unwrap_or(usize::MAX);
    if plane_heights.is_empty()
        || plane_heights.len() != expected
        || plane_heights.len() >= addressable
    {
        return Err(RenderError::PlaneHeightCount {
            expected,
            actual: plane_heights.len(),
        });
    }
    if plane_heights.iter().all(|height| height.is_finite()) {
        Ok(())
    } else {
        Err(RenderError::InvalidPlaneHeight)
    }
}

/// Packs a vertex after checking every plane and sector it references
/// exists.
fn gpu_vertex(
    vertex: &SceneVertex,
    planes: usize,
    sectors: usize,
) -> Result<GpuVertex, RenderError> {
    let light_sector = vertex.light_sector;
    if usize::try_from(light_sector).map_or(true, |sector| sector >= sectors) {
        return Err(RenderError::InvalidLightReference {
            sector: light_sector,
            sectors,
        });
    }
    let surface = match vertex.surface {
        SurfaceKind::Wall => SURFACE_WALL,
        SurfaceKind::DarkWall => SURFACE_DARK_WALL,
        SurfaceKind::BrightWall => SURFACE_BRIGHT_WALL,
        SurfaceKind::Plane => SURFACE_PLANE,
        SurfaceKind::Sky => SURFACE_SKY,
    };
    let check = |plane: u32| {
        if usize::try_from(plane).is_ok_and(|plane| plane < planes) {
            Ok(plane)
        } else {
            Err(RenderError::InvalidPlaneReference { plane, planes })
        }
    };
    if let Some(edge) = vertex.masked {
        return masked_vertex(vertex, edge, planes, [light_sector, surface]);
    }
    let height_plane = check(vertex.height_plane)?;
    let (limit_plane, limit_mode) = match vertex.height_limit {
        HeightLimit::None => (height_plane, LIMIT_NONE),
        HeightLimit::AtMost(plane) => (check(plane)?, LIMIT_AT_MOST),
        HeightLimit::AtLeast(plane) => (check(plane)?, LIMIT_AT_LEAST),
    };
    let (anchor_plane, anchor) = match vertex.texture_anchor {
        None => (NO_PLANE, [0.0, 0.0]),
        Some(anchor) => {
            if !anchor.offset.is_finite()
                || !anchor.texture_height.is_finite()
                || anchor.texture_height == 0.0
            {
                return Err(RenderError::InvalidPlaneHeight);
            }
            (check(anchor.plane)?, [anchor.offset, 1.0 / anchor.texture_height])
        }
    };
    Ok(GpuVertex {
        position: vertex.position,
        uv: vertex.uv,
        planes: [height_plane, limit_plane, limit_mode, anchor_plane],
        anchor,
        shade: [light_sector, surface],
        surface_id: vertex.surface_id.unwrap_or(NO_SURFACE),
    })
}

/// Packs an edge of a masked middle texture. Its plane slots hold the two
/// floor indices and its anchor the top offset and reciprocal height.
fn masked_vertex(
    vertex: &SceneVertex,
    edge: MaskedEdge,
    planes: usize,
    shade: [u32; 2],
) -> Result<GpuVertex, RenderError> {
    for floor in edge.floors {
        // The ceiling entry follows the floor entry.
        let ceiling = floor.checked_add(1);
        if !ceiling
            .and_then(|plane| usize::try_from(plane).ok())
            .is_some_and(|plane| plane < planes)
        {
            return Err(RenderError::InvalidPlaneReference {
                plane: floor,
                planes,
            });
        }
    }
    if !edge.top_offset.is_finite()
        || !edge.texture_height.is_finite()
        || edge.texture_height <= 0.0
    {
        return Err(RenderError::InvalidPlaneHeight);
    }
    let mode =
        MODE_MASKED + u32::from(edge.on_floor) + 2 * u32::from(edge.bottom);
    Ok(GpuVertex {
        position: vertex.position,
        uv: vertex.uv,
        planes: [edge.floors[0], edge.floors[1], mode, NO_PLANE],
        anchor: [edge.top_offset, 1.0 / edge.texture_height],
        shade,
        surface_id: vertex.surface_id.unwrap_or(NO_SURFACE),
    })
}

/// Checks a per-batch material table against the uploaded scene.
fn validate_batch_materials(
    materials: usize,
    batches: usize,
    batch_materials: &[usize],
) -> Result<(), RenderError> {
    if batch_materials.len() != batches {
        return Err(RenderError::BatchMaterialCount {
            expected: batches,
            actual: batch_materials.len(),
        });
    }
    if batch_materials.iter().all(|material| *material < materials) {
        Ok(())
    } else {
        Err(RenderError::InvalidSceneBatch)
    }
}

fn validate_batches(
    index_len: usize,
    material_len: usize,
    batches: &[SceneBatch],
) -> Result<(), RenderError> {
    for batch in batches {
        let end = batch
            .first_index
            .checked_add(batch.index_count)
            .ok_or(RenderError::InvalidSceneBatch)?;
        if batch.index_count == 0
            || !batch.index_count.is_multiple_of(3)
            || usize::try_from(end).map_or(true, |end| end > index_len)
            || batch.material >= material_len
        {
            return Err(RenderError::InvalidSceneBatch);
        }
    }
    Ok(())
}

pub(super) fn create_camera_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Redlink scene camera layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                // The fragment stage reads the sky scale.
                visibility: wgpu::ShaderStages::VERTEX
                    .union(wgpu::ShaderStages::FRAGMENT),
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float {
                        filterable: true,
                    },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

pub(super) fn create_material_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Redlink wall material layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float {
                        filterable: true,
                    },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(
                    wgpu::SamplerBindingType::Filtering,
                ),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(32),
                },
                count: None,
            },
        ],
    })
}

/// Whether any texel of two-byte (index, coverage) `texels` is transparent
/// to the scene shader, which treats coverage below one half as a hole.
fn has_transparent_texels(texels: &[u8]) -> bool {
    texels.as_chunks::<2>().0.iter().any(|[_, coverage]| *coverage < 128)
}

/// Scene pipelines for one colour target set: opaque materials draw
/// without discarding, so hidden fragments are rejected before shading.
pub(super) struct ScenePipelines {
    pub(super) opaque: wgpu::RenderPipeline,
    pub(super) masked: wgpu::RenderPipeline,
}

pub(super) fn create_scene_pipelines(
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    material_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
    surface_ids: bool,
) -> ScenePipelines {
    let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
    let layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Redlink scene pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(material_layout)],
            immediate_size: 0,
        });
    let pipeline = |fragment| {
        create_scene_pipeline(
            device,
            &shader,
            &layout,
            surface_format,
            surface_ids,
            fragment,
        )
    };
    let (opaque, masked) = if surface_ids {
        ("fragment_with_surface", "fragment_masked_with_surface")
    } else {
        ("fragment_main", "fragment_masked")
    };
    ScenePipelines { opaque: pipeline(opaque), masked: pipeline(masked) }
}

fn create_scene_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    surface_format: wgpu::TextureFormat,
    surface_ids: bool,
    fragment_entry: &str,
) -> wgpu::RenderPipeline {
    let color = Some(wgpu::ColorTargetState {
        format: surface_format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    });
    let with_ids = [
        color.clone(),
        Some(wgpu::ColorTargetState {
            format: ID_FORMAT,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        }),
    ];
    let targets: &[Option<wgpu::ColorTargetState>] =
        if surface_ids { &with_ids } else { std::slice::from_ref(&color) };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Redlink wall scene pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 12,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32x4,
                        offset: 20,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 36,
                        shader_location: 3,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32x2,
                        offset: 44,
                        shader_location: 4,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 52,
                        shader_location: 5,
                    },
                ],
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) struct DepthTarget {
    _texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
}

pub(super) fn create_depth_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> DepthTarget {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Redlink scene depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    DepthTarget { _texture: texture, view }
}

mod culling;

#[cfg(test)]
mod tests;
