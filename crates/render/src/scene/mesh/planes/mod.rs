//! Floor and ceiling polygons: one per subsector and plane.

use std::collections::BTreeSet;

use glam::Vec3;
use redlink_resources::{
    DecodedMap, FlatCatalog, LumpName, MapSector, MapSidedef,
    resolve_base_subsector_sector,
};

mod ceiling_openings;
mod free_standing;
mod level_areas;
mod open_steps;
mod render_sector;

use ceiling_openings::CeilingOpenings;
pub(super) use free_standing::joined_lines;
use free_standing::{FreeStandingLines, ShownPlanes};
use open_steps::OpenSteps;

use super::leaves::{bsp_cell_polygons, subsector_polygon};
use super::polygon::{centroid, polygon_area, polygon_is_strictly_convex};
use super::sector_lines::SectorLines;
use super::{
    HeightLimit, PlaneKind, SKY_FLAT, SceneBatch, SceneDiagnostics, SceneError,
    SceneFloorBatch, SceneMaterial, SceneMaterialKind, ScenePlane, SceneVertex,
    Sky, SurfaceKind, SurfaceOwner, VertexHeight, VertexLight, finite_f32,
};
#[expect(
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
    moving: &BTreeSet<usize>,
    changing_floors: &BTreeSet<usize>,
    floor_batches: &mut Vec<SceneFloorBatch>,
) -> Result<SceneDiagnostics, SceneError> {
    let segs: Vec<_> = map.segs().collect();
    let lines: Vec<_> = map.linedefs().collect();
    let boundaries = render_sector::Boundaries::new(&lines, sidedefs, vertices);
    let sector_lines = SectorLines::new(&lines, sidedefs, vertices);
    let free_standing =
        FreeStandingLines::new(&lines, sidedefs, vertices, &sector_lines);
    let ceiling_openings =
        CeilingOpenings::new(&lines, sidedefs, sectors, vertices, moving);
    let open_steps = OpenSteps::new(
        &lines,
        sidedefs,
        sectors,
        vertices,
        moving,
        &ceiling_openings,
    );
    let mut bsp_polygons =
        bsp_cell_polygons(map, vertices, &sector_lines).into_iter();
    let mut diagnostics = SceneDiagnostics {
        subsectors_total: map.subsectors().len(),
        ..SceneDiagnostics::default()
    };
    for (subsector_index, subsector) in map.subsectors().enumerate() {
        let leaf = bsp_polygons.next().unwrap_or_default();
        let pieces = leaf.own;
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
        // The largest piece stands for the leaf where one polygon is needed.
        let largest = pieces
            .iter()
            .max_by(|first, second| {
                polygon_area(first).total_cmp(&polygon_area(second))
            })
            .or_else(|| leaf.handed.first().map(|(_, piece)| piece));
        let Some(polygon) = largest else {
            diagnostics.rejected_bsp_cells += 1;
            diagnostics.rejected_bsp_cell_indices.push(subsector_index);
            continue;
        };
        diagnostics.bounded_bsp_cells += 1;
        if !pieces.iter().all(|piece| polygon_is_strictly_convex(piece)) {
            diagnostics.invalid_plane_polygons += 1;
            diagnostics.invalid_plane_polygon_indices.push(subsector_index);
            continue;
        }
        diagnostics.valid_plane_polygons += 1;
        let (sector_index, mixed) =
            resolve_base_subsector_sector(run, &lines, sidedefs)
                .ok_or(SceneError::InvalidSubsector(subsector_index))?;
        if mixed {
            diagnostics.mixed_sector_subsectors += 1;
            diagnostics.mixed_sector_subsector_indices.push(subsector_index);
        }
        let plane_sector = boundaries
            .for_self_referencing_leaf(run, polygon)
            .unwrap_or(sector_index);
        let surrounded =
            run.iter().find_map(|seg| seg.linedef).and_then(|line| {
                free_standing.surrounded_parts(
                    line,
                    plane_sector,
                    &pieces,
                    sectors,
                    moving,
                )
            });
        // Split alike and drawn last, so that planes at one height agree.
        let own: Vec<_> = match &surrounded {
            Some(parts) => parts.iter().map(|(piece, _)| piece).collect(),
            None => pieces.iter().collect(),
        };
        let around = surrounded
            .iter()
            .flatten()
            .filter_map(|(piece, shown)| Some(((*shown)?, piece)));
        let whole = |sector| ShownPlanes {
            sector,
            floor: true,
            ceiling: true,
            step: None,
        };
        let handed =
            leaf.handed.iter().map(|(sector, piece)| (whole(*sector), piece));
        let mut parts: Vec<(ShownPlanes, Vec<_>)> = Vec::new();
        for (shown, piece) in handed.chain(around) {
            match parts.iter_mut().find(|(other, _)| *other == shown) {
                Some((_, pieces)) => pieces.push(piece),
                None => parts.push((shown, vec![piece])),
            }
        }
        parts.push((whole(plane_sector), own));
        let past_steps: Vec<_> = parts
            .iter()
            .filter(|(shown, _)| *shown == whole(shown.sector))
            .flat_map(|(shown, pieces)| {
                pieces.iter().flat_map(|piece| {
                    open_steps
                        .shown_past(shown.sector, centroid(piece))
                        .map(|past| (past, vec![*piece]))
                })
            })
            .collect();
        parts.extend(past_steps);
        for (shown, pieces) in parts {
            let plane_sector = shown.sector;
            let rendered = sectors
                .get(plane_sector)
                .ok_or(SceneError::InvalidSubsector(subsector_index))?;
            let (above, ceiling) = pieces
                .first()
                .and_then(|piece| {
                    ceiling_openings.ceiling_across(
                        centroid(piece),
                        rendered.ceiling_height,
                    )
                })
                .and_then(|sector| Some((sector, sectors.get(sector)?)))
                .unwrap_or((plane_sector, rendered));
            for (plane, height, flat) in [
                (
                    ScenePlane::floor(plane_sector),
                    rendered.floor_height,
                    rendered.floor_flat,
                ),
                (
                    ScenePlane::ceiling(above),
                    ceiling.ceiling_height,
                    ceiling.ceiling_flat,
                ),
            ] {
                let Some(flat) = flat else { continue };
                let limit = shown.step.map_or(HeightLimit::None, |sector| {
                    HeightLimit::Past(ScenePlane { sector, kind: plane.kind })
                });
                let drawn = match plane.kind {
                    PlaneKind::Floor => shown.floor,
                    PlaneKind::Ceiling => shown.ceiling,
                };
                if !drawn {
                    continue;
                }
                let mutable_floor = plane.kind == PlaneKind::Floor
                    && changing_floors.contains(&plane.sector);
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
                    .and_then(|top| {
                        Some((top, sectors.get(top)?.ceiling_height))
                    });
                let (plane, height) = match group_top {
                    Some((top, height)) => (ScenePlane::ceiling(top), height),
                    None => (plane, height),
                };
                for piece in &pieces {
                    if mutable_floor {
                        floor_batches.push(SceneFloorBatch {
                            sector: plane.sector,
                            batch: batches.len(),
                        });
                    }
                    append_plane(
                        piece,
                        subsector_index,
                        height,
                        VertexHeight { plane, limit },
                        material,
                        surface,
                        scene_vertices,
                        indices,
                        materials,
                        batches,
                    )?;
                }
            }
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

#[expect(
    clippy::too_many_arguments,
    reason = "one plane appends to all scene buffers"
)]
pub(super) fn append_plane(
    polygon: &[redlink_resources::MapVertex],
    subsector: usize,
    initial: i32,
    height: VertexHeight,
    key: SceneMaterial,
    surface: SurfaceKind,
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
) -> Result<(), SceneError> {
    let plane = height.plane;
    let base = u32::try_from(vertices.len())
        .map_err(|_| SceneError::TooManyVertices)?;
    for point in polygon {
        let x = finite_f32("subsector X", point.x)?;
        let map_y = finite_f32("subsector Y", point.y)?;
        vertices.push(SceneVertex {
            position: Vec3::new(x, initial as f32, -map_y),
            uv: [x / 64.0, -map_y / 64.0],
            height,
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
