pub mod mesh;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh};
use wgpu::util::DeviceExt;

pub(super) fn native_scene_shader() -> std::borrow::Cow<'static, str> {
    std::borrow::Cow::Borrowed(concat!(
        include_str!("scene_tables_native.wgsl"),
        include_str!("scene.wgsl"),
    ))
}

use crate::backend::{self, RendererBackend};
pub use culling::CullingStats;
use culling::SceneCulling;
pub use gpu_culling::GpuCullingMode;
pub(crate) use gpu_culling::GpuCullingPipeline;
use gpu_culling::{CullingPhase, GpuCulling};
pub(crate) use hierarchical_depth::{
    HierarchicalDepth, HierarchicalDepthPipeline,
};
use material::{UploadedMaterial, upload_colormap, upload_material};
pub use occlusion_probe::OcclusionSample;
use occlusion_probe::{OcclusionProbe, ProbeTargets};
pub(super) use pipeline::{
    DepthTarget, ScenePipelines, create_camera_layout, create_depth_target,
    create_material_layout, create_scene_pipelines,
};
use web_time::Instant;

use crate::visibility::{NO_SURFACE, surface_words};
use crate::{
    HeightLimit, MaskedEdge, PALETTE_SIZE, RenderError, SceneBatch,
    SceneCluster, SceneUpload, SceneVertex, SurfaceKind,
};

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
    /// Texels per classic tic and texture width (zero disables scrolling).
    scroll: [u32; 2],
}

/// Colormap row classic Doom draws a surface with: 0 is the brightest of
/// [`crate::LIGHT_ROWS`]. This is the reference for `colormap_row` in the shader.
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
    /// Unit view direction projected on the ground, in X and Z.
    forward: [f32; 3],
    /// In the final word of the existing 16-byte aligned camera slot.
    level_tics: u32,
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
/// at [`SKY_TOP_SLOPE`], as in the classic full-height view. A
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
/// `edges[0]` to just before `edges[1]` (see [`material::sky_edges`]). This is the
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

/// Display height of a world unit against its width, from the original's
/// 320x200 view shown at 4:3.
pub(crate) const PIXEL_STRETCH: f32 = 1.2;

/// Horizontal field of view of a full-surface 4:3 view. Wider surfaces show
/// more to the sides and narrower ones less above and below.
pub(crate) const HORIZONTAL_FOV_DEGREES: f32 = 90.0;

/// Projection whose half view angles have the given horizontal and vertical
/// tangents.
pub(crate) fn perspective(tangents: [f32; 2]) -> Mat4 {
    rh::proj::directx::perspective(
        2.0 * tangents[1].atan(),
        tangents[0] / tangents[1],
        1.0,
        32_768.0,
    )
}

/// View slope of the top edge of the original's full-height view: 100 rows
/// above the horizon on its 160-column projection. The sky's 100 rows above
/// the horizon fill it at any field of view, because the sky is fixed to the
/// world.
const SKY_TOP_SLOPE: f32 = 100.0 / 160.0;

/// Sky rows per unit of view slope.
fn sky_rows_per_slope() -> f32 {
    100.0 / SKY_TOP_SLOPE
}

pub(super) struct UploadedScene {
    pub(super) vertex_buffer: wgpu::Buffer,
    pub(super) index_buffer: wgpu::Buffer,
    materials: Vec<UploadedMaterial>,
    pub(super) batches: Vec<SceneBatch>,
    /// Material each batch is currently drawn with, by batch index.
    pub(super) batch_materials: Vec<usize>,
    culling: SceneCulling,
    culling_stats: CullingStats,
    /// Created on the first occlusion sample request.
    occlusion_probe: Option<OcclusionProbe>,
    /// Culls clusters on the GPU when enabled.
    gpu_culling: Option<GpuCulling>,
    camera_buffer: wgpu::Buffer,
    plane_buffer: wgpu::Buffer,
    plane_uniform_data: Option<Vec<[f32; 4]>>,
    plane_count: usize,
    light_buffer: wgpu::Buffer,
    light_uniform_data: Option<Vec<[i32; 4]>>,
    light_count: usize,
    _colormap: wgpu::Texture,
    pub(super) camera_bind_group: wgpu::BindGroup,
    /// Bitset words covering the largest surface ID; zero without IDs.
    pub(super) surface_words: u32,
}

fn scene_table_usage(uniform: bool) -> wgpu::BufferUsages {
    let binding = if uniform {
        wgpu::BufferUsages::UNIFORM
    } else {
        wgpu::BufferUsages::STORAGE
    };
    binding | wgpu::BufferUsages::COPY_DST
}

impl UploadedScene {
    /// Draws the parts of every batch that may be in view with its current
    /// material: opaque materials first, then masked ones, each with its
    /// pipeline.
    pub(super) fn draw(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &ScenePipelines,
    ) {
        let started = Instant::now();
        let mut stats = CullingStats {
            frames: 1,
            gpu_frames: u64::from(self.gpu_culling.is_some()),
            ..CullingStats::default()
        };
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
                if let Some(gpu) = &self.gpu_culling {
                    let clusters = self.culling.batch_cluster_range(index);
                    pass.set_bind_group(1, &material.bind_group, &[]);
                    stats.draws += 1;
                    stats.indices_total += u64::from(batch.index_count);
                    if clusters.is_empty() {
                        stats.indices_drawn += u64::from(batch.index_count);
                        pass.draw_indexed(
                            batch.first_index
                                ..batch.first_index + batch.index_count,
                            0,
                            0..1,
                        );
                    } else {
                        stats.clusters_tested += clusters.len() as u64;
                        gpu.draw(pass, index, clusters, CullingPhase::First);
                    }
                    continue;
                }
                let mut bound = false;
                self.culling.visible_ranges(
                    index,
                    batch,
                    &mut stats,
                    |range| {
                        if !bound {
                            pass.set_bind_group(1, &material.bind_group, &[]);
                            bound = true;
                        }
                        pass.draw_indexed(range, 0, 0..1);
                    },
                );
            }
        }
        stats.record_time = started.elapsed();
        self.culling_stats += stats;
    }

    /// Draws the clusters found visible after the first phase's depth,
    /// when the frame culls by occlusion.
    pub(super) fn draw_second_phase(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &ScenePipelines,
    ) {
        let Some(gpu) = self.gpu_culling.as_ref().filter(|gpu| gpu.phased())
        else {
            return;
        };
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
            for (index, material) in self.batch_materials.iter().enumerate() {
                let clusters = self.culling.batch_cluster_range(index);
                let Some(material) = self
                    .materials
                    .get(*material)
                    .filter(|material| material.masked == masked)
                else {
                    continue;
                };
                if clusters.is_empty() {
                    continue;
                }
                pass.set_bind_group(1, &material.bind_group, &[]);
                gpu.draw(pass, index, clusters, CullingPhase::Second);
            }
        }
    }

    /// Culls this scene's clusters on the GPU with `pipeline`, also by
    /// occlusion when `occlusion` is set, or on the CPU without a pipeline.
    pub(super) fn set_gpu_culling(
        &mut self,
        device: &wgpu::Device,
        pipeline: Option<&GpuCullingPipeline>,
        occlusion: bool,
    ) {
        self.gpu_culling = pipeline.and_then(|pipeline| {
            GpuCulling::new(device, pipeline, &self.culling, occlusion)
        });
    }

    /// Records the GPU culling pass that this frame's first scene draws
    /// read. With `hierarchy`, the frame culls by occlusion in two phases.
    pub(super) fn record_gpu_culling(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        pipeline: &GpuCullingPipeline,
        hierarchy: Option<(&HierarchicalDepth, [f32; 4])>,
    ) {
        if let Some(gpu) = &mut self.gpu_culling {
            gpu.record(
                device,
                encoder,
                queue,
                pipeline,
                &self.culling,
                hierarchy,
            );
        }
    }

    /// Whether the frame recorded last draws a second occlusion phase.
    pub(super) fn culls_in_two_phases(&self) -> bool {
        self.gpu_culling.as_ref().is_some_and(GpuCulling::phased)
    }

    /// Records the second phase's culling against the filled `hierarchy`.
    pub(super) fn record_second_culling(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &GpuCullingPipeline,
    ) {
        if let Some(gpu) = &self.gpu_culling {
            gpu.record_second(encoder, pipeline);
        }
    }

    /// Asks to measure occlusion on the next frame that can.
    pub(super) fn request_occlusion_sample(&mut self, device: &wgpu::Device) {
        let clusters = self.culling.cluster_count();
        self.occlusion_probe
            .get_or_insert_with(|| OcclusionProbe::new(device, clusters))
            .request();
    }

    /// Records the occlusion probe after the scene pass when one is due.
    pub(super) fn record_occlusion_probe(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        viewport: (u32, u32, u32, u32),
        pipeline: &wgpu::RenderPipeline,
    ) {
        let Some(probe) =
            self.occlusion_probe.as_mut().filter(|probe| probe.wants_frame())
        else {
            return;
        };
        self.culling.frustum_visible_clusters(probe.ranges_mut());
        probe.record(
            encoder,
            &ProbeTargets {
                depth,
                viewport,
                pipeline,
                camera: &self.camera_bind_group,
                vertices: &self.vertex_buffer,
                indices: &self.index_buffer,
            },
        );
    }

    /// Starts reading back a probe recorded this frame.
    pub(super) fn end_occlusion_probe(&mut self) {
        if let Some(probe) = &mut self.occlusion_probe {
            probe.end_frame();
        }
    }

    /// A completed occlusion sample, without blocking.
    pub(super) fn collect_occlusion_sample(
        &mut self,
        device: &wgpu::Device,
    ) -> Option<OcclusionSample> {
        self.occlusion_probe.as_mut()?.collect(device)
    }

    /// Culling work since the last call.
    pub(super) fn take_culling_stats(&mut self) -> CullingStats {
        std::mem::take(&mut self.culling_stats)
    }

    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_layout: &wgpu::BindGroupLayout,
        material_layout: &wgpu::BindGroupLayout,
        data: SceneUpload<'_>,
        backend: RendererBackend,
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
        if backend.supports_visibility()
            && u64::from(surface_words) * 4 > max_bytes
        {
            return Err(RenderError::TooManySurfaces);
        }
        let uniform_tables = backend.uses_uniform_scene_tables();
        if uniform_tables
            && (plane_heights.len() > backend::webgl2::MAX_TABLE_VALUES
                || sector_lights.len() > backend::webgl2::MAX_TABLE_VALUES)
        {
            return Err(RenderError::WebGl2SceneTooLarge);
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
        let light_uniform_data =
            uniform_tables.then(|| backend::webgl2::pack_i32(sector_lights));
        let light_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene sector lights"),
                contents: light_uniform_data.as_ref().map_or_else(
                    || bytemuck::cast_slice(sector_lights),
                    |packed| bytemuck::cast_slice(packed),
                ),
                usage: scene_table_usage(uniform_tables),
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
                    forward: [1.0, 0.0, 0.0],
                    level_tics: 0,
                }),
                usage: wgpu::BufferUsages::UNIFORM
                    | wgpu::BufferUsages::COPY_DST,
            });
        let plane_uniform_data =
            uniform_tables.then(|| backend::webgl2::pack_f32(plane_heights));
        let plane_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Redlink scene plane heights"),
                contents: plane_uniform_data.as_ref().map_or_else(
                    || bytemuck::cast_slice(plane_heights),
                    |packed| bytemuck::cast_slice(packed),
                ),
                usage: scene_table_usage(uniform_tables),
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
        let culling = SceneCulling::new(
            batches,
            clusters,
            plane_heights,
            &cluster_height_planes(clusters, indices, &vertices),
        )?;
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
            culling_stats: CullingStats::default(),
            occlusion_probe: None,
            gpu_culling: None,
            camera_buffer,
            plane_buffer,
            plane_uniform_data,
            plane_count: plane_heights.len(),
            light_buffer,
            light_uniform_data,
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
        if let Some(packed) = &mut self.plane_uniform_data {
            backend::webgl2::update_f32(packed, plane_heights);
            queue.write_buffer(
                &self.plane_buffer,
                0,
                bytemuck::cast_slice(packed),
            );
        } else {
            queue.write_buffer(
                &self.plane_buffer,
                0,
                bytemuck::cast_slice(plane_heights),
            );
        }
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
        &mut self,
        queue: &wgpu::Queue,
        sector_lights: &[i32],
    ) -> Result<(), RenderError> {
        if sector_lights.len() != self.light_count {
            return Err(RenderError::SectorLightCount {
                expected: self.light_count,
                actual: sector_lights.len(),
            });
        }
        if let Some(packed) = &mut self.light_uniform_data {
            backend::webgl2::update_i32(packed, sector_lights);
            queue.write_buffer(
                &self.light_buffer,
                0,
                bytemuck::cast_slice(packed),
            );
        } else {
            queue.write_buffer(
                &self.light_buffer,
                0,
                bytemuck::cast_slice(sector_lights),
            );
        }
        Ok(())
    }

    pub(super) fn update_camera(
        &mut self,
        queue: &wgpu::Queue,
        position: [f32; 3],
        forward: [f32; 3],
        level_tics: u32,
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
        let view =
            rh::view::look_to_mat4(position, forward.normalize(), Vec3::Y);
        let view_projection = perspective(tangents) * view;
        self.culling.set_view_projection(view_projection);
        let uniform = CameraUniform {
            view_projection: view_projection.to_cols_array_2d(),
            position: position.extend(sky_rows_per_slope()).to_array(),
            forward: Vec3::new(forward.x, 0.0, forward.z)
                .try_normalize()
                .unwrap_or(Vec3::X)
                .to_array(),
            level_tics,
        };
        queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::bytes_of(&uniform),
        );
        Ok(())
    }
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

/// Plane-table entries each cluster's vertex heights follow, sorted.
fn cluster_height_planes(
    clusters: &[SceneCluster],
    indices: &[u32],
    vertices: &[GpuVertex],
) -> Vec<Vec<u32>> {
    clusters
        .iter()
        .map(|cluster| {
            let start = cluster.first_index as usize;
            let end = start + cluster.index_count as usize;
            let mut planes: Vec<u32> = indices
                .get(start..end)
                .unwrap_or_default()
                .iter()
                .filter_map(|index| vertices.get(*index as usize))
                .flat_map(|vertex| height_planes(vertex.planes))
                .collect();
            planes.sort_unstable();
            planes.dedup();
            planes
        })
        .collect()
}

/// Plane-table entries a packed vertex's height can take, as the shader
/// computes it: its plane and limit plane, and for a masked edge also the
/// ceilings that follow both floors.
const fn height_planes([height, limit, mode, _]: [u32; 4]) -> [u32; 4] {
    if mode >= MODE_MASKED {
        [height, limit, height.saturating_add(1), limit.saturating_add(1)]
    } else {
        [height, limit, height, limit]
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
        scroll: [
            vertex.wall_scroll.texels_per_tic,
            u32::from(vertex.wall_scroll.texture_width),
        ],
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
        scroll: [
            vertex.wall_scroll.texels_per_tic,
            u32::from(vertex.wall_scroll.texture_width),
        ],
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

mod culling;
mod gpu_culling;
mod hierarchical_depth;
mod material;
mod occlusion_probe;
mod pipeline;

#[cfg(test)]
mod tests;
