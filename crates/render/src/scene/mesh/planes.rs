//! Floor and ceiling polygons: one per subsector and plane.

use std::collections::BTreeSet;

use glam::Vec3;
use redlink_resources::{
    DecodedMap, FlatCatalog, LumpName, MapLinedef, MapSector, MapSidedef,
};

mod render_sector;

use super::geometry::{
    bsp_cell_polygons, polygon_is_strictly_convex, subsector_polygon,
};
use super::{
    PlaneKind, SKY_FLAT, SceneBatch, SceneDiagnostics, SceneError,
    SceneFloorBatch, SceneMaterial, SceneMaterialKind, ScenePlane, SceneVertex,
    Sky, SurfaceKind, SurfaceOwner, VertexLight, finite_f32, unlimited,
};
#[allow(
    clippy::too_many_arguments,
    reason = "scene buffers form one explicit conversion boundary"
)]
pub(super) fn append_planes(
    map: &DecodedMap,
    vertices: &[redlink_resources::MapVertex],
    sidedefs: &[MapSidedef],
    sectors: &[MapSector],
    flats: &FlatCatalog,
    sky: Option<Sky<'_>>,
    scene_vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
    changing_floors: &BTreeSet<usize>,
    floor_batches: &mut Vec<SceneFloorBatch>,
) -> Result<SceneDiagnostics, SceneError> {
    let segs: Vec<_> = map.segs().collect();
    let lines: Vec<_> = map.linedefs().collect();
    let boundaries = render_sector::Boundaries::new(&lines, sidedefs, vertices);
    let mut bsp_polygons = bsp_cell_polygons(map, vertices).into_iter();
    let mut diagnostics = SceneDiagnostics {
        subsectors_total: map.subsectors().len(),
        ..SceneDiagnostics::default()
    };
    for (subsector_index, subsector) in map.subsectors().enumerate() {
        let bsp_polygon = bsp_polygons.next().flatten();
        let Some(end) = subsector.first_seg.checked_add(subsector.seg_count)
        else {
            return Err(SceneError::InvalidSubsector(subsector_index));
        };
        let Some(run) = segs.get(subsector.first_seg..end) else {
            return Err(SceneError::InvalidSubsector(subsector_index));
        };
        if subsector_polygon(run, vertices).is_some() {
            diagnostics.closed_seg_chains += 1;
        }
        let Some(polygon) = bsp_polygon else {
            diagnostics.rejected_bsp_cells += 1;
            diagnostics.rejected_bsp_cell_indices.push(subsector_index);
            continue;
        };
        diagnostics.bounded_bsp_cells += 1;
        if !polygon_is_strictly_convex(&polygon) {
            diagnostics.invalid_plane_polygons += 1;
            diagnostics.invalid_plane_polygon_indices.push(subsector_index);
            continue;
        }
        diagnostics.valid_plane_polygons += 1;
        let (sector_index, mixed) = subsector_sector(run, &lines, sidedefs)
            .ok_or(SceneError::InvalidSubsector(subsector_index))?;
        if mixed {
            diagnostics.mixed_sector_subsectors += 1;
            diagnostics.mixed_sector_subsector_indices.push(subsector_index);
        }
        let sector = sectors
            .get(sector_index)
            .ok_or(SceneError::InvalidSubsector(subsector_index))?;
        let ceiling_index = boundaries
            .for_self_referencing_leaf(run, &polygon)
            .unwrap_or(sector_index);
        let ceiling = sectors
            .get(ceiling_index)
            .ok_or(SceneError::InvalidSubsector(subsector_index))?;
        for (plane, height, flat) in [
            (
                ScenePlane::floor(sector_index),
                sector.floor_height,
                sector.floor_flat,
            ),
            (
                ScenePlane::ceiling(ceiling_index),
                ceiling.ceiling_height,
                ceiling.ceiling_flat,
            ),
        ] {
            let Some(flat) = flat else { continue };
            let mutable_floor = plane.kind == PlaneKind::Floor
                && changing_floors.contains(&sector_index);
            let resolved = if mutable_floor {
                floor_material(flat, sky, flats)
                    .map(|material| (material, SurfaceKind::Plane))
            } else {
                plane_surface(flat, plane.kind, sky, flats)?
            };
            let Some((material, surface)) = resolved else {
                if mutable_floor {
                    return Err(SceneError::MissingFlat(flat));
                }
                continue;
            };
            // A sky ceiling is drawn at its group's highest ceiling.
            let group_top = sky
                .filter(|_| {
                    surface == SurfaceKind::Sky
                        && plane.kind == PlaneKind::Ceiling
                })
                .and_then(|sky| sky.top(plane.sector))
                .and_then(|top| Some((top, sectors.get(top)?.ceiling_height)));
            let (plane, height) = match group_top {
                Some((top, height)) => (ScenePlane::ceiling(top), height),
                None => (plane, height),
            };
            if mutable_floor {
                floor_batches.push(SceneFloorBatch {
                    sector: sector_index,
                    batch: batches.len(),
                });
            }
            append_plane(
                &polygon,
                subsector_index,
                height,
                plane,
                material,
                surface,
                scene_vertices,
                indices,
                materials,
                batches,
            )?;
        }
    }
    Ok(diagnostics)
}

/// Material for a floor whose projection can change with its flat.
pub(super) fn floor_material(
    flat: LumpName,
    sky: Option<Sky<'_>>,
    flats: &FlatCatalog,
) -> Option<SceneMaterial> {
    if let Some(sky) = sky.filter(|sky| sky.flat == flat) {
        return Some(SceneMaterial {
            name: sky.texture,
            kind: SceneMaterialKind::Sky,
        });
    }
    flats.get(flat)?;
    Some(SceneMaterial { name: flat, kind: SceneMaterialKind::Flat })
}

/// Material and surface kind of a plane drawn with `flat`, or `None` when
/// the plane is not drawn: an open-sky ceiling without a sky texture.
pub(super) fn plane_surface(
    flat: LumpName,
    kind: PlaneKind,
    sky: Option<Sky<'_>>,
    flats: &FlatCatalog,
) -> Result<Option<(SceneMaterial, SurfaceKind)>, SceneError> {
    if let Some(sky) = sky.filter(|sky| sky.flat == flat) {
        let material =
            SceneMaterial { name: sky.texture, kind: SceneMaterialKind::Wall };
        return Ok(Some((material, SurfaceKind::Sky)));
    }
    if kind == PlaneKind::Ceiling && flat.as_str() == SKY_FLAT {
        return Ok(None);
    }
    flats.get(flat).ok_or(SceneError::MissingFlat(flat))?;
    let material = SceneMaterial { name: flat, kind: SceneMaterialKind::Flat };
    Ok(Some((material, SurfaceKind::Plane)))
}

/// Resolves the sector a subsector's planes belong to, and whether its segs
/// disagree about it.
///
/// The first seg with a resolvable side decides, as in classic Doom and in
/// [`crate::RuntimeLevel`], so rendering and collision agree. Node builders
/// emit disagreeing segs for unclosed or self-referencing sectors; those
/// maps load and play in the original engine.
pub(super) fn subsector_sector(
    run: &[redlink_resources::MapSeg],
    lines: &[MapLinedef],
    sidedefs: &[MapSidedef],
) -> Option<(usize, bool)> {
    let mut sectors = run.iter().filter_map(|seg| {
        let line = lines.get(seg.linedef?)?;
        let side = match seg.direction {
            0 => line.front,
            1 => line.back,
            _ => None,
        }?;
        Some(sidedefs.get(side)?.sector)
    });
    let first = sectors.next()?;
    Some((first, sectors.any(|sector| sector != first)))
}

#[allow(
    clippy::too_many_arguments,
    reason = "one plane appends to all scene buffers"
)]
pub(super) fn append_plane(
    polygon: &[redlink_resources::MapVertex],
    subsector: usize,
    height: i32,
    plane: ScenePlane,
    key: SceneMaterial,
    surface: SurfaceKind,
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
) -> Result<(), SceneError> {
    let base = u32::try_from(vertices.len())
        .map_err(|_| SceneError::TooManyVertices)?;
    for point in polygon {
        let x = finite_f32("subsector X", point.x)?;
        let map_y = finite_f32("subsector Y", point.y)?;
        vertices.push(SceneVertex {
            position: Vec3::new(x, height as f32, -map_y),
            uv: [x / 64.0, -map_y / 64.0],
            height: unlimited(plane),
            texture_anchor: None,
            masked: None,
            light: VertexLight { sector: plane.sector, surface },
            owner: SurfaceOwner::Subsector(subsector),
            wall_scroll: super::WallScroll::default(),
        });
    }
    let before = indices.len();
    for index in 1..polygon.len().saturating_sub(1) {
        let middle = base
            + u32::try_from(index).map_err(|_| SceneError::TooManyVertices)?;
        let last = middle + 1;
        if plane.kind == PlaneKind::Ceiling {
            indices.extend([base, last, middle]);
        } else {
            indices.extend([base, middle, last]);
        }
    }
    let count = u32::try_from(indices.len() - before)
        .map_err(|_| SceneError::TooManyVertices)?;
    let material =
        materials.iter().position(|item| *item == key).unwrap_or_else(|| {
            materials.push(key);
            materials.len() - 1
        });
    batches.push(SceneBatch {
        material,
        first_index: u32::try_from(before)
            .map_err(|_| SceneError::TooManyVertices)?,
        index_count: count,
    });
    Ok(())
}
