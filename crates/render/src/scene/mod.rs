//! An uploaded map scene: its buffers, tables, per-frame updates and draw
//! calls.

pub mod mesh;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh};

pub(super) fn native_scene_shader() -> std::borrow::Cow<'static, str> {
    std::borrow::Cow::Borrowed(concat!(
        include_str!("scene_tables_native.wgsl"),
        include_str!("scene.wgsl"),
        include_str!("../tint.wgsl"),
    ))
}

use crate::backend::{RendererBackend, webgl2};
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
    SKY_CAP_FADE_ROWS, classic_colormap_row, classic_sky_texel,
    defined_sky_texel, dynamic_sky_offset, sky_cap_weight, sky_texture_row,
    stretched_sky_fade_rows, stretched_sky_row, transferred_sky_texel,
};
use table::{SCROLL_VALUES, SceneTable, scroll_values};
use web_time::Instant;

use crate::blend_order::Blended;
use crate::gpu;
use crate::mesh::TextureShift;
use crate::tint::Tints;
use crate::view::{PixelRect, perspective};
use crate::visibility::{NO_SURFACE, surface_words};
use crate::world::WorldSprites;
use crate::{
    BlendOrder, HeightLimit, MaskedEdge, MaterialLayer, PALETTE_SIZE,
    RenderError, SceneBatch, SceneCluster, SceneUpload, SceneVertex, ViewLight,
};
use vertex::{
    GpuVertex, cluster_height_planes, cluster_height_reach, gpu_vertex,
    validate_batch_materials, validate_batches, validate_plane_heights,
    validate_scene,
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
    /// Fills the 16-byte slot.
    unused: u32,
    /// Light steps added to every sector light, the fixed colormap row or
    /// -1, whether the sky takes it too, and the [`SkyMode`].
    lighting: [i32; 4],
}

impl CameraUniform {
    /// Bound until the first camera update.
    const INITIAL: Self = Self {
        view_projection: Mat4::IDENTITY.to_cols_array_2d(),
        position: [0.0; 4],
        forward: [1.0, 0.0, 0.0],
        unused: 0,
        lighting: [0; 4],
    };
}

/// How the sky's rows are placed. The codes must match the shader's.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum SkyMode {
    /// Row 100 on the horizon, whatever the texture's height, as in the
    /// original.
    #[default]
    Classic = 0,
    /// The whole texture over the height of a level view.
    Stretched = 1,
    /// A tall texture's bottom 128 rows placed as a classic sky; see
    /// [`dynamic_sky_offset`].
    Dynamic = 2,
}

pub(super) struct UploadedScene {
    pub(super) sky_mode: SkyMode,
    pub(super) vertex_buffer: wgpu::Buffer,
    pub(super) index_buffer: wgpu::Buffer,
    materials: Vec<UploadedMaterial>,
    pub(super) batches: Vec<SceneBatch>,
    /// Material each batch is currently drawn with, by batch index.
    pub(super) batch_materials: Vec<usize>,
    clipped_steps: Vec<bool>,
    blend_order: BlendOrder,
    /// What blends over the scene, far to near as last drawn.
    blended: Vec<Blended>,
    /// Where the camera is on the map.
    eye: [f32; 2],
    culling: SceneCulling,
    culling_stats: CullingStats,
    /// Present when clusters are culled on the GPU instead of the CPU.
    gpu_culling: Option<GpuCulling>,
    /// Created on the first occlusion sample request.
    occlusion_probe: Option<OcclusionProbe>,
    camera_buffer: wgpu::Buffer,
    plane_heights: SceneTable<f32>,
    sector_lights: SceneTable<i32>,
    texture_scrolls: SceneTable<i32>,
    colormap: wgpu::Texture,
    /// Light on true colors, if a material has any.
    pub(super) tints: Option<Tints>,
    pub(super) camera_bind_group: wgpu::BindGroup,
    /// Bitset words covering the largest surface ID; zero without IDs.
    pub(super) surface_words: u32,
}

impl UploadedScene {
    /// Draws the parts of every batch that may be in view with its current
    /// material: opaque materials first, then masked ones, each with its
    /// pipeline. Leaves the translucent ones to [`Self::draw_blended`].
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
                let Some(material) = self.materials.get(*material) else {
                    continue;
                };
                let clipped =
                    self.clipped_steps.get(index).copied().unwrap_or(false);
                if (material.masked || clipped) != masked || material.blended {
                    continue;
                }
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

    /// Blends the translucent batches that may be in view and the translucent
    /// ones of `sprites` over the scene, far to near.
    pub(super) fn draw_blended(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &ScenePipelines,
        sprites: &WorldSprites,
        surface_ids: bool,
    ) {
        let points = sprites.translucent_points();
        if self.blend_order.is_empty() && points.len() == 0 {
            return;
        }
        let started = Instant::now();
        let mut stats = CullingStats::default();
        self.blend_order.with_sprites(self.eye, points, &mut self.blended);
        // The material bound for batches; `None` also after a sprite, which
        // binds buffers of its own.
        let mut bound = None;
        for &blended in &self.blended {
            let index = match blended {
                Blended::Batch(index) => index,
                Blended::Sprite(index) => {
                    sprites.draw_translucent(pass, surface_ids, index);
                    bound = None;
                    continue;
                }
            };
            let (Some(batch), Some(&material)) =
                (self.batches.get(index), self.batch_materials.get(index))
            else {
                continue;
            };
            let uploaded = self.materials.get(material);
            let Some(uploaded) = uploaded.filter(|it| it.blended) else {
                continue;
            };
            self.culling.visible_ranges(index, batch, &mut stats, |range| {
                if bound.is_none() {
                    pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                    pass.set_index_buffer(
                        self.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    pass.set_pipeline(&pipelines.blended);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                }
                if bound != Some(material) {
                    pass.set_bind_group(1, &uploaded.bind_group, &[]);
                    bound = Some(material);
                }
                pass.draw_indexed(range, 0, 0..1);
            });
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
        viewport: PixelRect,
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
        [camera_layout, material_layout]: [&wgpu::BindGroupLayout; 2],
        data: SceneUpload<'_>,
        tints: Option<Tints>,
        backend: RendererBackend,
        step_edges: &[(u32, [f32; 4])],
    ) -> Result<Self, RenderError> {
        validate_scene(&data)?;
        let SceneUpload {
            vertices,
            indices,
            materials,
            batches,
            clusters,
            blend_order,
            plane_heights,
            sector_lights,
            scroll_count,
            colormap,
        } = data;
        let surface_words = checked_surface_words(device, backend, vertices)?;
        let scrolls =
            scroll_values(&vec![TextureShift::default(); scroll_count]);
        if backend.uses_uniform_scene_tables()
            && plane_heights.len().max(sector_lights.len()).max(scrolls.len())
                > webgl2::MAX_TABLE_VALUES
        {
            return Err(RenderError::WebGl2SceneTooLarge);
        }
        let mut vertices = vertices
            .iter()
            .map(|vertex| {
                gpu_vertex(
                    vertex,
                    plane_heights.len(),
                    sector_lights.len(),
                    scroll_count,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        // These flats have world-aligned UVs and no texture anchor.
        // Reuse those four floats for the two endpoints.
        for &(index, [ax, az, bx, bz]) in step_edges {
            if let Some(v) = vertices.get_mut(index as usize)
                && v.planes[2] == vertex::LIMIT_PAST
            {
                v.planes[2] = vertex::LIMIT_EDGE;
                v.uv = [ax, az];
                v.anchor = [bx, bz];
            }
        }
        let mut clipped_steps = Vec::new();
        if !step_edges.is_empty() {
            for batch in batches {
                let start = batch.first_index as usize;
                let range = start..start + batch.index_count as usize;
                clipped_steps.push(
                    indices.get(range).unwrap_or_default().iter().any(|&i| {
                        vertices
                            .get(i as usize)
                            .is_some_and(|v| v.planes[2] == vertex::LIMIT_EDGE)
                    }),
                );
            }
        }
        // Validated by the colormap upload to hold at least one full row.
        let lit_row = colormap
            .pixels
            .get(..PALETTE_SIZE as usize * 4)
            .unwrap_or_default();
        let colormap = upload_colormap(device, queue, colormap)?;
        let vertex_buffer = gpu::filled_buffer(
            device,
            "Redlink scene vertices",
            bytemuck::cast_slice(&vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let index_buffer = gpu::filled_buffer(
            device,
            "Redlink scene indices",
            bytemuck::cast_slice(indices),
            wgpu::BufferUsages::INDEX,
        );
        let camera_buffer = gpu::filled_buffer(
            device,
            "Redlink scene camera",
            bytemuck::bytes_of(&CameraUniform::INITIAL),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let plane_table = SceneTable::new(
            device,
            backend,
            "Redlink scene plane heights",
            plane_heights,
        );
        let light_table = SceneTable::new(
            device,
            backend,
            "Redlink scene sector lights",
            sector_lights,
        );
        let scroll_table = SceneTable::new(
            device,
            backend,
            "Redlink scene texture scrolls",
            &scrolls,
        );
        let camera_bind_group = create_camera_bind_group(
            device,
            camera_layout,
            camera_buffer.as_entire_binding(),
            plane_table.binding(),
            light_table.binding(),
            scroll_table.binding(),
            [
                &colormap,
                tints.as_ref().map_or(&Tints::unused(device), Tints::texture),
            ],
        );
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
        if !blend_order.fits(batches.len()) {
            return Err(RenderError::InvalidSceneBatch);
        }
        let culling = SceneCulling::new(
            batches,
            clusters,
            plane_heights,
            &cluster_height_planes(clusters, indices, &vertices),
            &cluster_height_reach(clusters, indices, &vertices),
        )?;
        Ok(Self {
            sky_mode: SkyMode::Classic,
            vertex_buffer,
            index_buffer,
            materials,
            clipped_steps,
            batches: batches.to_vec(),
            batch_materials: batches
                .iter()
                .map(|batch| batch.material)
                .collect(),
            blend_order: blend_order.clone(),
            blended: Vec::new(),
            eye: [0.0; 2],
            culling,
            culling_stats: CullingStats::default(),
            gpu_culling: None,
            occlusion_probe: None,
            camera_buffer,
            plane_heights: plane_table,
            sector_lights: light_table,
            texture_scrolls: scroll_table,
            colormap,
            tints,
            camera_bind_group,
            surface_words,
        })
    }

    pub(super) fn update_plane_heights(
        &mut self,
        queue: &wgpu::Queue,
        plane_heights: &[f32],
    ) -> Result<(), RenderError> {
        validate_plane_heights(plane_heights, self.plane_heights.len())?;
        if self.culling.set_plane_heights(plane_heights)
            && let Some(gpu) = &mut self.gpu_culling
        {
            gpu.invalidate_bounds();
        }
        self.plane_heights.write(queue, plane_heights);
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

    pub(super) fn scroll_skies(&mut self, queue: &wgpu::Queue, seconds: f64) {
        for material in &mut self.materials {
            material.scroll_sky(queue, seconds);
        }
    }

    pub(super) fn update_material(
        &self,
        queue: &wgpu::Queue,
        material: usize,
        layer: MaterialLayer,
        texels: &[u8],
    ) -> Result<(), RenderError> {
        self.materials
            .get(material)
            .ok_or(RenderError::InvalidSceneBatch)?
            .replace_texels(queue, layer, texels)
    }

    pub(super) fn update_sector_lights(
        &mut self,
        queue: &wgpu::Queue,
        sector_lights: &[i32],
    ) -> Result<(), RenderError> {
        if sector_lights.len() != self.sector_lights.len() {
            return Err(RenderError::SectorLightCount {
                expected: self.sector_lights.len(),
                actual: sector_lights.len(),
            });
        }
        self.sector_lights.write(queue, sector_lights);
        Ok(())
    }

    pub(super) fn update_texture_scrolls(
        &mut self,
        queue: &wgpu::Queue,
        scrolls: &[TextureShift],
    ) -> Result<(), RenderError> {
        let values = scroll_values(scrolls);
        if values.len() != self.texture_scrolls.len() {
            return Err(RenderError::TextureScrollCount {
                expected: (self.texture_scrolls.len() / SCROLL_VALUES)
                    .saturating_sub(1),
                actual: scrolls.len(),
            });
        }
        self.texture_scrolls.write(queue, &values);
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
        self.eye = [position.x, -position.z];
        let sky_scale = match self.sky_mode {
            SkyMode::Stretched => tangents[1],
            SkyMode::Classic | SkyMode::Dynamic => sky_rows_per_slope(),
        };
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
            unused: 0,
            lighting: [
                light.extra_light,
                light
                    .fixed_colormap
                    .and_then(|row| i32::try_from(row).ok())
                    .unwrap_or(-1),
                i32::from(light.fixed_sky),
                self.sky_mode as i32,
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

/// The [`UploadedScene::surface_words`] of `vertices`, when the device can
/// report that many surfaces.
fn checked_surface_words(
    device: &wgpu::Device,
    backend: RendererBackend,
    vertices: &[SceneVertex],
) -> Result<u32, RenderError> {
    let words = surface_words(vertices.iter().map(|vertex| vertex.surface_id))?;
    let max_bytes = device.limits().max_storage_buffer_binding_size;
    if backend.supports_visibility() && u64::from(words) * 4 > max_bytes {
        return Err(RenderError::TooManySurfaces);
    }
    Ok(words)
}

fn create_camera_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    camera: wgpu::BindingResource<'_>,
    plane_heights: wgpu::BindingResource<'_>,
    sector_lights: wgpu::BindingResource<'_>,
    texture_scrolls: wgpu::BindingResource<'_>,
    palettes: [&wgpu::Texture; 2],
) -> wgpu::BindGroup {
    let [colormap, tints] = palettes.map(|texture| {
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Redlink scene camera bindings"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: camera },
            wgpu::BindGroupEntry { binding: 1, resource: plane_heights },
            wgpu::BindGroupEntry { binding: 2, resource: sector_lights },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&colormap),
            },
            wgpu::BindGroupEntry { binding: 4, resource: texture_scrolls },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(&tints),
            },
        ],
    })
}

mod culling;
mod gpu_culling;
mod material;
mod occlusion_probe;
mod pipeline;
mod shading;
mod table;
mod vertex;

#[cfg(test)]
mod tests;
