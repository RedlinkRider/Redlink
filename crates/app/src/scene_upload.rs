//! The startup scene in the renderer's terms: vertex and plane conversion
//! and the one-time scene upload.

use redlink_render::mesh::{
    HeightLimit, MapScene, PlaneKind, SceneMaterialKind, ScenePlane,
    SceneVertex, SurfaceKind,
};
use redlink_render::{
    HeightLimit as RenderHeightLimit, MaskedEdge as RenderMaskedEdge, Renderer,
    SceneBatch as RenderSceneBatch, SceneCluster as RenderSceneCluster,
    SceneColormap, SceneMaterial as RenderSceneMaterial, SceneUpload,
    SceneVertex as RenderSceneVertex, SurfaceKind as RenderSurfaceKind,
    TextureAnchor as RenderTextureAnchor,
};

use crate::AppError;
use crate::startup::SceneAssets;

/// Converts the startup scene and its assets for the renderer and uploads
/// them with the current plane heights and sector lights.
pub(super) fn upload_scene(
    renderer: &mut Renderer<'_>,
    scene: &MapScene,
    assets: &SceneAssets,
    plane_heights: &[f32],
    sector_lights: &[i32],
) -> Result<(), AppError> {
    let vertices = scene
        .vertices
        .iter()
        .map(render_vertex)
        .collect::<Result<Vec<_>, _>>()?;
    let materials: Vec<_> = assets
        .materials
        .iter()
        .zip(&scene.materials)
        .map(|(material, descriptor)| RenderSceneMaterial {
            width: u32::from(material.width),
            height: u32::from(material.height),
            texels: &material.texels,
            sky_projection: descriptor.kind == SceneMaterialKind::Sky,
            cut_out: descriptor.kind == SceneMaterialKind::MaskedWall,
        })
        .collect();
    let batches: Vec<_> = scene
        .batches
        .iter()
        .map(|batch| RenderSceneBatch {
            material: batch.material,
            first_index: batch.first_index,
            index_count: batch.index_count,
        })
        .collect();
    let clusters: Vec<_> = scene
        .clusters
        .iter()
        .map(|cluster| RenderSceneCluster {
            batch: cluster.batch,
            first_index: cluster.first_index,
            index_count: cluster.index_count,
            min: cluster.min,
            max: cluster.max,
        })
        .collect();
    renderer.set_scene(SceneUpload {
        vertices: &vertices,
        indices: &scene.indices,
        materials: &materials,
        batches: &batches,
        clusters: &clusters,
        plane_heights,
        sector_lights,
        colormap: SceneColormap {
            rows: assets.colormap_rows,
            pixels: &assets.colormap,
        },
    })?;
    Ok(())
}

fn render_plane(plane: ScenePlane) -> Result<u32, AppError> {
    u32::try_from(plane.height_index())
        .map_err(|_| AppError::TooManyRenderPlanes)
}

fn render_vertex(vertex: &SceneVertex) -> Result<RenderSceneVertex, AppError> {
    Ok(RenderSceneVertex {
        position: vertex.position.to_array(),
        uv: vertex.uv,
        height_plane: render_plane(vertex.height.plane)?,
        height_limit: match vertex.height.limit {
            HeightLimit::None => RenderHeightLimit::None,
            HeightLimit::AtMost(plane) => {
                RenderHeightLimit::AtMost(render_plane(plane)?)
            }
            HeightLimit::AtLeast(plane) => {
                RenderHeightLimit::AtLeast(render_plane(plane)?)
            }
        },
        texture_anchor: vertex
            .texture_anchor
            .map(|anchor| {
                Ok::<_, AppError>(RenderTextureAnchor {
                    plane: render_plane(anchor.plane)?,
                    offset: anchor.offset,
                    texture_height: anchor.texture_height,
                })
            })
            .transpose()?,
        masked: vertex
            .masked
            .map(|edge| {
                let floor = |sector| {
                    render_plane(ScenePlane { sector, kind: PlaneKind::Floor })
                };
                Ok::<_, AppError>(RenderMaskedEdge {
                    floors: [floor(edge.sectors[0])?, floor(edge.sectors[1])?],
                    on_floor: edge.on_floor,
                    top_offset: edge.top_offset,
                    texture_height: edge.texture_height,
                    bottom: edge.bottom,
                    same_floor: edge.same_floor,
                    same_ceiling: edge.same_ceiling,
                })
            })
            .transpose()?,
        light_sector: u32::try_from(vertex.light.sector)
            .map_err(|_| AppError::TooManyRenderPlanes)?,
        surface: match vertex.light.surface {
            SurfaceKind::Wall => RenderSurfaceKind::Wall,
            SurfaceKind::DarkWall => RenderSurfaceKind::DarkWall,
            SurfaceKind::BrightWall => RenderSurfaceKind::BrightWall,
            SurfaceKind::Plane => RenderSurfaceKind::Plane,
            SurfaceKind::Sky => RenderSurfaceKind::Sky,
        },
        surface_id: vertex.owner.id(),
        wall_scroll: vertex.wall_scroll,
    })
}
