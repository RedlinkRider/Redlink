//! Checks a scene's geometry and packs its vertices for the GPU.

use bytemuck::{Pod, Zeroable};

use super::table::MAX_SCROLL;
use super::{
    HeightLimit, MaskedEdge, NO_SURFACE, RenderError, SceneBatch, SceneCluster,
    SceneUpload, SceneVertex,
};
use crate::SurfaceKind;
use crate::mesh::TextureScroll;

/// Marks a vertex without a texture anchor; must match `scene.wgsl`.
pub(super) const NO_PLANE: u32 = u32::MAX;
pub(super) const LIMIT_NONE: u32 = 0;
pub(super) const LIMIT_AT_MOST: u32 = 1;
pub(super) const LIMIT_AT_LEAST: u32 = 2;
pub(super) const LIMIT_PAST: u32 = 3;
/// A plane past a step, clipped to its far edge in the current view.
pub(super) const LIMIT_EDGE: u32 = 4;
/// First of four masked-edge modes: add 1 when placed from the floor and
/// 2 for the bottom edge. Must match `scene.wgsl`.
pub(super) const MODE_MASKED: u32 = 5;
/// Surface codes; must match `scene.wgsl`.
pub(super) const SURFACE_WALL: u32 = 0;
pub(super) const SURFACE_DARK_WALL: u32 = 1;
pub(super) const SURFACE_BRIGHT_WALL: u32 = 2;
pub(super) const SURFACE_PLANE: u32 = 3;
pub(super) const SURFACE_SKY: u32 = 4;
/// Bits of the surface code, below the colormap's entry; must match
/// `scene.wgsl`.
const SURFACE_BITS: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct GpuVertex {
    pub(super) position: [f32; 3],
    pub(super) uv: [f32; 2],
    /// Height plane, limit plane, limit mode, anchor plane.
    pub(super) planes: [u32; 4],
    /// Anchor offset and reciprocal texture height.
    pub(super) anchor: [f32; 2],
    /// Light sector, and the surface code with the colormap's entry above it:
    /// 0 for none, or else one more than its place in the light table.
    pub(super) shade: [u32; 2],
    /// Opaque surface ID, or `NO_SURFACE`.
    pub(super) surface_id: u32,
    /// Texture-scroll entry, 0 for a texture that stands still, and texture
    /// width.
    pub(super) scroll: [u32; 2],
}

/// Checks that a scene has something to draw, and its indices and plane
/// heights. Vertices and batches are checked as they are uploaded.
pub(super) fn validate_scene(
    scene: &SceneUpload<'_>,
) -> Result<(), RenderError> {
    let SceneUpload { vertices, indices, materials, batches, .. } = scene;
    if vertices.is_empty()
        || indices.is_empty()
        || !indices.len().is_multiple_of(3)
        || materials.is_empty()
        || batches.is_empty()
    {
        return Err(RenderError::EmptyScene);
    }
    if let Some(index) = indices.iter().copied().find(|index| {
        usize::try_from(*index).map_or(true, |index| index >= vertices.len())
    }) {
        return Err(RenderError::InvalidSceneIndex {
            index,
            vertices: vertices.len(),
        });
    }
    validate_plane_heights(scene.plane_heights, scene.plane_heights.len())
}

pub(super) fn validate_plane_heights(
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
pub(super) fn cluster_height_planes(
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

/// How far each cluster's vertices may reach below its lowest and above its
/// highest plane: a masked texture hangs from a plane by its offset and
/// height, unclipped where the planes on both sides are alike.
pub(super) fn cluster_height_reach(
    clusters: &[SceneCluster],
    indices: &[u32],
    vertices: &[GpuVertex],
) -> Vec<[f32; 2]> {
    clusters
        .iter()
        .map(|cluster| {
            let start = cluster.first_index as usize;
            let end = start + cluster.index_count as usize;
            indices
                .get(start..end)
                .unwrap_or_default()
                .iter()
                .filter_map(|index| vertices.get(*index as usize))
                .filter(|vertex| vertex.planes[2] >= MODE_MASKED)
                .fold([0.0_f32, 0.0], |[below, above], vertex| {
                    let [top, reciprocal_height] = vertex.anchor;
                    let bottom = top - reciprocal_height.recip();
                    // One that scrolls may be anywhere.
                    let moved =
                        if vertex.scroll[0] == 0 { 0.0 } else { MAX_SCROLL };
                    [below.min(bottom - moved), above.max(top + moved)]
                })
        })
        .collect()
}

/// Plane-table entries a packed vertex's height can take, as the shader
/// computes it: its plane and limit plane, and for a masked edge also the
/// ceilings that follow both floors.
pub(super) const fn height_planes(
    [height, limit, mode, _]: [u32; 4],
) -> [u32; 4] {
    if mode >= MODE_MASKED {
        [height, limit, height.saturating_add(1), limit.saturating_add(1)]
    } else {
        [height, limit, height, limit]
    }
}

/// Packs a vertex after checking every plane and sector it references exists.
pub(super) fn gpu_vertex(
    vertex: &SceneVertex,
    planes: usize,
    sectors: usize,
    scrolls: usize,
) -> Result<GpuVertex, RenderError> {
    let light_sector = vertex.light_sector;
    if usize::try_from(light_sector).map_or(true, |sector| sector >= sectors) {
        return Err(RenderError::InvalidLightReference {
            sector: light_sector,
            sectors,
        });
    }
    let colormap = match vertex.colormap {
        None => 0,
        Some(entry) if (entry as usize) < sectors => entry + 1,
        Some(sector) => {
            return Err(RenderError::InvalidLightReference { sector, sectors });
        }
    };
    let scroll = scroll_reference(vertex.scroll, scrolls)?;
    let surface = match vertex.surface {
        SurfaceKind::Wall => SURFACE_WALL,
        SurfaceKind::DarkWall => SURFACE_DARK_WALL,
        SurfaceKind::BrightWall => SURFACE_BRIGHT_WALL,
        SurfaceKind::Plane => SURFACE_PLANE,
        SurfaceKind::Sky => SURFACE_SKY,
    } | colormap << SURFACE_BITS;
    let check = |plane: u32| {
        if usize::try_from(plane).is_ok_and(|plane| plane < planes) {
            Ok(plane)
        } else {
            Err(RenderError::InvalidPlaneReference { plane, planes })
        }
    };
    if let Some(edge) = vertex.masked {
        return masked_vertex(
            vertex,
            edge,
            planes,
            [light_sector, surface],
            scroll,
        );
    }
    let height_plane = check(vertex.height_plane)?;
    let (limit_plane, limit_mode) = match vertex.height_limit {
        HeightLimit::None => (height_plane, LIMIT_NONE),
        HeightLimit::AtMost(plane) => (check(plane)?, LIMIT_AT_MOST),
        HeightLimit::AtLeast(plane) => (check(plane)?, LIMIT_AT_LEAST),
        HeightLimit::Past(plane) => (check(plane)?, LIMIT_PAST),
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
        scroll,
    })
}

/// The packed table entry and texture width of `scroll`, after checking the
/// entry. The table starts with one for textures that stand still.
fn scroll_reference(
    scroll: TextureScroll,
    scrolls: usize,
) -> Result<[u32; 2], RenderError> {
    let entry = match scroll.entry {
        None => 0,
        Some(entry) if (entry as usize) < scrolls => entry.saturating_add(1),
        Some(entry) => {
            return Err(RenderError::InvalidScrollReference {
                entry,
                entries: scrolls,
            });
        }
    };
    Ok([entry, u32::from(scroll.texture_width)])
}

/// Packs an edge of a masked middle texture. Its plane slots hold the two
/// floor indices and its anchor the top offset and reciprocal height.
fn masked_vertex(
    vertex: &SceneVertex,
    edge: MaskedEdge,
    planes: usize,
    shade: [u32; 2],
    scroll: [u32; 2],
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
    let mode = MODE_MASKED
        + u32::from(edge.on_floor)
        + 2 * u32::from(edge.bottom)
        + 4 * u32::from(edge.same_floor)
        + 8 * u32::from(edge.same_ceiling)
        + 16 * u32::from(!edge.lower_texture)
        + 32 * u32::from(!edge.upper_texture)
        + 64 * u32::from(edge.sky_ceiling);
    Ok(GpuVertex {
        position: vertex.position,
        uv: vertex.uv,
        planes: [edge.floors[0], edge.floors[1], mode, NO_PLANE],
        anchor: [edge.top_offset, 1.0 / edge.texture_height],
        shade,
        surface_id: vertex.surface_id.unwrap_or(NO_SURFACE),
        scroll,
    })
}

/// Checks a per-batch material table against the uploaded scene.
pub(super) fn validate_batch_materials(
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

pub(super) fn validate_batches(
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
