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
use gpu_culling::GpuCulling;
pub(crate) use gpu_culling::GpuCullingPipeline;
use material::{UploadedMaterial, upload_colormap, upload_material};
pub use occlusion_probe::OcclusionSample;
use occlusion_probe::{OcclusionProbe, ProbeTargets};
pub(super) use pipeline::{
    DepthTarget, ScenePipelines, create_camera_layout, create_depth_target,
    create_material_layout, create_scene_pipelines,
};
use shading::sky_rows_per_slope;
pub use shading::{
    SKY_CAP_FADE_ROWS, classic_colormap_row, classic_sky_texel, sky_cap_weight,
    sky_texture_row, stretched_sky_fade_rows, stretched_sky_row,
};
use web_time::Instant;

use crate::visibility::{NO_SURFACE, surface_words};
use crate::{
    HeightLimit, MaskedEdge, PALETTE_SIZE, RenderError, SceneBatch,
    SceneCluster, SceneUpload, SceneVertex, ViewLight,
};
use vertex::{
    GpuVertex, cluster_height_planes, cluster_height_reach, gpu_vertex,
    validate_batch_materials, validate_batches, validate_plane_heights,
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
    /// World-space eye position, then the sky rows per unit of view slope,
    /// or the view slope of half the view's height when the sky is stretched.
    position: [f32; 4],
    /// Unit view direction projected on the ground, in X and Z, with the
    /// slope of the view's pitch in Y.
    forward: [f32; 3],
    /// In the final word of the existing 16-byte aligned camera slot.
    level_tics: u32,
    /// Light steps added to every sector light, the fixed colormap row or
    /// -1, whether the sky takes it too, and whether it is stretched.
    lighting: [i32; 4],
}

/// Display height of a world unit against its width, from the original's
/// 320x200 view shown at 4:3.
pub(crate) const PIXEL_STRETCH: f32 = 1.2;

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

pub(super) struct UploadedScene {
    /// Whether the sky is stretched to the view's height.
    pub(super) stretch_sky: bool,
    pub(super) vertex_buffer: wgpu::Buffer,
    pub(super) index_buffer: wgpu::Buffer,
    materials: Vec<UploadedMaterial>,
    pub(super) batches: Vec<SceneBatch>,
    /// Material each batch is currently drawn with, by batch index.
    pub(super) batch_materials: Vec<usize>,
    culling: SceneCulling,
    culling_stats: CullingStats,
    /// Present when clusters are culled on the GPU instead of the CPU.
    gpu_culling: Option<GpuCulling>,
    /// Created on the first occlusion sample request.
    occlusion_probe: Option<OcclusionProbe>,
    camera_buffer: wgpu::Buffer,
    plane_buffer: wgpu::Buffer,
    plane_uniform_data: Option<Vec<[f32; 4]>>,
    plane_count: usize,
    light_buffer: wgpu::Buffer,
    light_uniform_data: Option<Vec<[i32; 4]>>,
    light_count: usize,
    colormap: wgpu::Texture,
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
                let clusters = self.culling.batch_cluster_range(index);
                if let Some(gpu) = &self.gpu_culling
                    && !clusters.is_empty()
                {
                    pass.set_bind_group(1, &material.bind_group, &[]);
                    gpu.draw(pass, index, &clusters);
                    stats.draws += 1;
                    stats.clusters_tested += clusters.len() as u64;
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

    /// Culls this scene's clusters with `pipeline` from now on.
    pub(super) fn cull_on_gpu(
        &mut self,
        device: &wgpu::Device,
        pipeline: &GpuCullingPipeline,
    ) {
        self.gpu_culling = GpuCulling::new(device, pipeline, &self.culling);
    }

    /// Records the GPU culling that [`Self::draw`] relies on, when enabled.
    pub(super) fn record_gpu_culling(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        pipeline: &GpuCullingPipeline,
    ) {
        if let Some(gpu) = &mut self.gpu_culling {
            gpu.record(encoder, queue, pipeline, &self.culling);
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
                    lighting: [0; 4],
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
            &cluster_height_reach(clusters, indices, &vertices),
        )?;
        Ok(Self {
            stretch_sky: false,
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
            gpu_culling: None,
            occlusion_probe: None,
            camera_buffer,
            plane_buffer,
            plane_uniform_data,
            plane_count: plane_heights.len(),
            light_buffer,
            light_uniform_data,
            light_count: sector_lights.len(),
            colormap,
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
        if self.culling.set_plane_heights(plane_heights)
            && let Some(gpu) = &mut self.gpu_culling
        {
            gpu.invalidate_bounds();
        }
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

    /// Rewrites the colormap with another PLAYPAL palette's lit rows.
    pub(super) fn set_palette(
        &self,
        queue: &wgpu::Queue,
        colormap: &[u8],
    ) -> Result<(), RenderError> {
        crate::image::rewrite_palette_rows(queue, &self.colormap, colormap)
    }

    pub(super) fn update_camera(
        &mut self,
        queue: &wgpu::Queue,
        position: [f32; 3],
        forward: [f32; 3],
        level_tics: u32,
        light: ViewLight,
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
        let sky_scale =
            if self.stretch_sky { tangents[1] } else { sky_rows_per_slope() };
        let level = Vec3::new(forward.x, 0.0, forward.z);
        let pitch = forward.y / level.length().max(0.001 * forward.length());
        let uniform = CameraUniform {
            view_projection: view_projection.to_cols_array_2d(),
            position: position.extend(sky_scale).to_array(),
            forward: level
                .try_normalize()
                .unwrap_or(Vec3::X)
                .with_y(pitch)
                .to_array(),
            level_tics,
            lighting: [
                light.extra_light,
                light
                    .fixed_colormap
                    .and_then(|row| i32::try_from(row).ok())
                    .unwrap_or(-1),
                i32::from(light.fixed_sky),
                i32::from(self.stretch_sky),
            ],
        };
        queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::bytes_of(&uniform),
        );
        Ok(())
    }
}

mod culling;
mod gpu_culling;
mod material;
mod occlusion_probe;
mod pipeline;
mod shading;
mod vertex;

#[cfg(test)]
mod tests;
