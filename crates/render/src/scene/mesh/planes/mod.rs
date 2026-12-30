//! Floor and ceiling polygons: one per subsector and plane.

use glam::Vec3;
use redlink_resources::{
    DecodedMap, LumpName, MapLinedef, MapSeg, MapVertex,
    resolve_base_subsector_sector,
};

mod ceiling_openings;
mod free_standing;
mod level_areas;
mod open_steps;
mod render_sector;

use ceiling_openings::CeilingOpenings;
pub(super) use free_standing::joined_lines;
use free_standing::{FreeStandingLines, ShownPlanes, SurroundedPart};
use open_steps::OpenSteps;

use super::buffers::{MeshBuffers, to_index};
use super::leaves::{
    LeafPlanes, bsp_cell_polygons, leaf_segs, subsector_polygon,
};
use super::polygon::{centroid, polygon_area, polygon_is_strictly_convex};
use super::sector_lines::SectorLines;
use super::{
    HeightLimit, OwnSky, Pictures, PlaneKind, SKY_FLAT, SceneDiagnostics,
    SceneError, SceneInputs, SceneMaterial, SceneMaterialKind, ScenePlane,
    ScenePlaneBatch, SceneVertex, Sky, SurfaceKind, SurfaceOwner,
    TextureScroll, VertexHeight, VertexLight, finite_f32,
};

/// Appends the floor and ceiling of every BSP leaf.
pub(super) fn append_planes(
    map: &DecodedMap,
    inputs: &SceneInputs<'_>,
    mesh: &mut MeshBuffers,
) -> Result<SceneDiagnostics, SceneError> {
    let segs: Vec<_> = map.segs().collect();
    let lines: Vec<_> = map.linedefs().collect();
    let sector_lines =
        SectorLines::new(&lines, inputs.sidedefs, inputs.vertices);
    let builder = PlaneBuilder::new(inputs, &lines, &sector_lines);
    let leaves =
        bsp_cell_polygons(map, inputs.sidedefs, inputs.vertices, &sector_lines);
    let mut diagnostics = SceneDiagnostics {
        subsectors_total: map.subsectors().len(),
        ..SceneDiagnostics::default()
    };
    for (index, (subsector, leaf)) in map.subsectors().zip(&leaves).enumerate()
    {
        let segs = leaf_segs(&subsector, &segs)
            .ok_or(SceneError::InvalidSubsector(index))?;
        if subsector_polygon(segs, inputs.vertices).is_some() {
            diagnostics.closed_seg_chains += 1;
        }
        let Some(polygon) = check_leaf(leaf, index, &mut diagnostics) else {
            continue;
        };
        let (sector, mixed) =
            resolve_base_subsector_sector(segs, &lines, inputs.sidedefs)
                .ok_or(SceneError::InvalidSubsector(index))?;
        if mixed {
            diagnostics.mixed_sector_subsectors += 1;
            diagnostics.mixed_sector_subsector_indices.push(index);
        }
        let sector = builder
            .boundaries
            .for_self_referencing_leaf(segs, polygon)
            .unwrap_or(sector);
        let surrounded = builder.surrounded_parts(segs, sector, &leaf.own);
        for part in builder.shown_parts(sector, leaf, surrounded.as_deref()) {
            builder.append_part(index, &part, mesh)?;
        }
    }
    Ok(diagnostics)
}

/// Counts the leaf in `diagnostics` and returns the polygon that stands for
/// it where one is needed, its largest. `None` when it can't be drawn.
fn check_leaf<'a>(
    leaf: &'a LeafPlanes,
    index: usize,
    diagnostics: &mut SceneDiagnostics,
) -> Option<&'a [MapVertex]> {
    let largest = leaf
        .own
        .iter()
        .max_by(|first, second| {
            polygon_area(first).total_cmp(&polygon_area(second))
        })
        .or_else(|| leaf.handed.first().map(|(_, piece)| piece));
    let Some(polygon) = largest else {
        diagnostics.rejected_bsp_cells += 1;
        diagnostics.rejected_bsp_cell_indices.push(index);
        return None;
    };
    diagnostics.bounded_bsp_cells += 1;
    if !leaf.own.iter().all(|piece| polygon_is_strictly_convex(piece)) {
        diagnostics.invalid_plane_polygons += 1;
        diagnostics.invalid_plane_polygon_indices.push(index);
        return None;
    }
    diagnostics.valid_plane_polygons += 1;
    Some(polygon)
}

/// Pieces of a leaf and the planes drawn in them.
struct ShownPart<'a> {
    shown: ShownPlanes,
    edge: Option<[MapVertex; 2]>,
    pieces: Vec<&'a Vec<MapVertex>>,
}

/// Decides which sectors' planes show in each leaf, and draws them.
struct PlaneBuilder<'a> {
    inputs: &'a SceneInputs<'a>,
    boundaries: render_sector::Boundaries,
    free_standing: FreeStandingLines<'a>,
    ceiling_openings: CeilingOpenings,
    open_steps: OpenSteps,
}

impl<'a> PlaneBuilder<'a> {
    fn new(
        inputs: &'a SceneInputs<'a>,
        lines: &[MapLinedef],
        sector_lines: &'a SectorLines,
    ) -> Self {
        let &SceneInputs { vertices, sidedefs, sectors, moving, .. } = inputs;
        let ceiling_openings =
            CeilingOpenings::new(lines, sidedefs, sectors, vertices, moving);
        Self {
            inputs,
            boundaries: render_sector::Boundaries::new(
                lines, sidedefs, vertices,
            ),
            free_standing: FreeStandingLines::new(
                lines,
                sidedefs,
                vertices,
                sector_lines,
            ),
            open_steps: OpenSteps::new(
                lines,
                sidedefs,
                sectors,
                vertices,
                moving,
                &ceiling_openings,
            ),
            ceiling_openings,
        }
    }

    /// The leaf's pieces split where the sector around its line changes.
    fn surrounded_parts(
        &self,
        segs: &[MapSeg],
        sector: usize,
        pieces: &[Vec<MapVertex>],
    ) -> Option<Vec<SurroundedPart>> {
        self.free_standing.surrounded_parts(
            segs.iter().find_map(|seg| seg.linedef)?,
            sector,
            pieces,
            self.inputs.sectors,
            self.inputs.moving,
        )
    }

    /// Every set of planes shown somewhere in a leaf of `sector`, with the
    /// pieces it shows in.
    fn shown_parts<'p>(
        &self,
        sector: usize,
        leaf: &'p LeafPlanes,
        surrounded: Option<&'p [SurroundedPart]>,
    ) -> Vec<ShownPart<'p>> {
        let handed = leaf
            .handed
            .iter()
            .map(|(sector, piece)| (ShownPlanes::whole(*sector), piece));
        let around = surrounded
            .into_iter()
            .flatten()
            .filter_map(|(piece, shown)| Some(((*shown)?, piece)));
        let mut parts: Vec<ShownPart<'_>> = Vec::new();
        for (shown, piece) in handed.chain(around) {
            match parts.iter_mut().find(|part| part.shown == shown) {
                Some(part) => part.pieces.push(piece),
                None => parts.push(ShownPart {
                    shown,
                    edge: None,
                    pieces: vec![piece],
                }),
            }
        }
        // Split alike and drawn last, so that planes at one height agree.
        parts.push(ShownPart {
            shown: ShownPlanes::whole(sector),
            edge: None,
            pieces: match surrounded {
                Some(parts) => parts.iter().map(|(piece, _)| piece).collect(),
                None => leaf.own.iter().collect(),
            },
        });
        let past_steps: Vec<_> = parts
            .iter()
            .filter(|part| part.shown == ShownPlanes::whole(part.shown.sector))
            .flat_map(|part| {
                part.pieces.iter().flat_map(|piece| {
                    self.open_steps
                        .shown_past(part.shown.sector, centroid(piece))
                        .map(|(shown, edge)| ShownPart {
                            shown,
                            edge,
                            pieces: vec![*piece],
                        })
                })
            })
            .collect();
        parts.extend(past_steps);
        parts
    }

    fn append_part(
        &self,
        subsector: usize,
        part: &ShownPart<'_>,
        mesh: &mut MeshBuffers,
    ) -> Result<(), SceneError> {
        let shown = part.shown;
        let sector = self
            .inputs
            .sectors
            .get(shown.sector)
            .ok_or(SceneError::InvalidSubsector(subsector))?;
        if shown.floor {
            let floor = ScenePlane::floor(shown.sector);
            self.append_shown(floor, subsector, part, mesh)?;
        }
        if shown.ceiling {
            let above = part
                .pieces
                .first()
                .and_then(|piece| {
                    self.ceiling_openings
                        .ceiling_across(centroid(piece), sector.ceiling_height)
                })
                .filter(|above| *above < self.inputs.sectors.len())
                .unwrap_or(shown.sector);
            let ceiling = ScenePlane::ceiling(above);
            self.append_shown(ceiling, subsector, part, mesh)?;
        }
        Ok(())
    }

    /// Draws `plane` in all pieces of `part`, unless it has no flat or is
    /// open sky.
    fn append_shown(
        &self,
        plane: ScenePlane,
        subsector: usize,
        part: &ShownPart<'_>,
        mesh: &mut MeshBuffers,
    ) -> Result<(), SceneError> {
        let &SceneInputs { changing_planes, sky, .. } = self.inputs;
        let gates = self
            .inputs
            .deep_water
            .sky_gates(plane.sector)
            .filter(|_| plane.kind == PlaneKind::Ceiling)
            .filter(|_| sky.is_some_and(|sky| sky.top(plane.sector).is_some()));
        if let Some([sky, other]) = gates {
            // The sky over deep water stays up; below it, its surface shows.
            for (changing, gate) in [(false, sky), (true, other)] {
                let limit = HeightLimit::Past(gate);
                self.append_limited(
                    (plane, limit),
                    changing,
                    subsector,
                    part,
                    mesh,
                )?;
            }
            return Ok(());
        }
        let limit = part.shown.step.map_or(HeightLimit::None, |sector| {
            HeightLimit::Past(ScenePlane { sector, kind: plane.kind })
        });
        let changing = changing_planes.contains(&plane);
        self.append_limited((plane, limit), changing, subsector, part, mesh)
    }

    /// Draws a plane while its limit allows, with a flat that may be
    /// `changing`.
    fn append_limited(
        &self,
        (plane, limit): (ScenePlane, HeightLimit),
        changing: bool,
        subsector: usize,
        part: &ShownPart<'_>,
        mesh: &mut MeshBuffers,
    ) -> Result<(), SceneError> {
        let &SceneInputs { sectors, pictures, sky, .. } = self.inputs;
        let Some(sector) = sectors.get(plane.sector) else { return Ok(()) };
        let (height, flat) = match plane.kind {
            PlaneKind::Floor => (sector.floor_height, sector.floor_flat),
            PlaneKind::Ceiling => (sector.ceiling_height, sector.ceiling_flat),
        };
        let Some(flat) = flat else { return Ok(()) };
        let own_sky = self.inputs.own_sky(plane);
        let drawn = match changing_plane_material(flat, sky, own_sky, pictures)
        {
            Some(material) if changing => Some((material, SurfaceKind::Plane)),
            _ => plane_surface(flat, plane.kind, sky, own_sky, pictures),
        };
        let Some((material, surface)) = drawn else { return Ok(()) };
        // A sky ceiling is drawn at its group's highest ceiling.
        let group_top = sky
            .filter(|_| {
                surface == SurfaceKind::Sky && plane.kind == PlaneKind::Ceiling
            })
            .and_then(|sky| sky.top(plane.sector))
            .and_then(|top| Some((top, sectors.get(top)?.ceiling_height)));
        let (plane, initial_height) = match group_top {
            Some((top, height)) => (ScenePlane::ceiling(top), height),
            None => (plane, height),
        };
        let drawn = DrawnPlane {
            subsector,
            initial_height,
            height: VertexHeight { plane, limit },
            material,
            surface,
            own_sky: own_sky.filter(|_| surface == SurfaceKind::Sky).copied(),
            scroll: self.inputs.plane_scroll(plane),
            light_sector: self.inputs.light_sector(plane),
            colormap: self.inputs.colormap_row(plane.sector),
        };
        for piece in &part.pieces {
            if changing {
                let own_sky = self.inputs.transferred_sky(plane.sector);
                let own_sky =
                    own_sky.map(|sky| mesh.material_index(sky.material));
                mesh.plane_batches.push(ScenePlaneBatch {
                    plane,
                    batch: mesh.batches.len(),
                    own_sky,
                });
            }
            if let Some([a, b]) = part.edge
                && surface == SurfaceKind::Plane
            {
                let edge = [a.x as f32, -a.y as f32, b.x as f32, -b.y as f32];
                mesh.step_edges.push((mesh.batches.len(), edge));
            }
            append_plane(piece, &drawn, mesh)?;
        }
        Ok(())
    }
}

/// Material for a plane whose projection can change with its flat. `own_sky`
/// is the sky it shows instead of the map's; here it is drawn without
/// the offsets of its sidedef.
pub(super) fn changing_plane_material(
    flat: LumpName,
    sky: Option<Sky<'_>>,
    own_sky: Option<&OwnSky>,
    pictures: Pictures<'_>,
) -> Option<SceneMaterial> {
    if let Some(sky) = sky.filter(|sky| sky.flat == flat) {
        let of_map =
            SceneMaterial { name: sky.texture, kind: SceneMaterialKind::Sky };
        return Some(own_sky.map_or(of_map, |own| own.material));
    }
    pictures.of_plane(flat)?;
    Some(SceneMaterial { name: flat, kind: SceneMaterialKind::Flat })
}

/// Material and surface kind of a plane drawn with `flat`, or `None` when
/// the plane is not drawn: an open-sky ceiling without a sky texture, or a
/// flat that no WAD has.
pub(super) fn plane_surface(
    flat: LumpName,
    kind: PlaneKind,
    sky: Option<Sky<'_>>,
    own_sky: Option<&OwnSky>,
    pictures: Pictures<'_>,
) -> Option<(SceneMaterial, SurfaceKind)> {
    if let Some(sky) = sky.filter(|sky| sky.flat == flat) {
        let of_map =
            SceneMaterial { name: sky.texture, kind: SceneMaterialKind::Wall };
        let material = own_sky.map_or(of_map, |own| own.material);
        return Some((material, SurfaceKind::Sky));
    }
    if kind == PlaneKind::Ceiling && flat.as_str() == SKY_FLAT {
        return None;
    }
    pictures.of_plane(flat)?;
    let material = SceneMaterial { name: flat, kind: SceneMaterialKind::Flat };
    Some((material, SurfaceKind::Plane))
}

/// A floor or ceiling as drawn in one subsector.
pub(super) struct DrawnPlane {
    pub(super) subsector: usize,
    pub(super) initial_height: i32,
    pub(super) height: VertexHeight,
    pub(super) material: SceneMaterial,
    pub(super) surface: SurfaceKind,
    /// The sky drawn, if it is not the map's.
    pub(super) own_sky: Option<OwnSky>,
    pub(super) scroll: TextureScroll,
    pub(super) light_sector: usize,
    pub(super) colormap: Option<usize>,
}

/// Appends one convex polygon of a plane.
pub(super) fn append_plane(
    polygon: &[MapVertex],
    drawn: &DrawnPlane,
    mesh: &mut MeshBuffers,
) -> Result<(), SceneError> {
    let plane = drawn.height.plane;
    let scroll = drawn.own_sky.map_or(drawn.scroll, |sky| sky.scroll);
    let base = to_index(mesh.vertices.len())?;
    for point in polygon {
        let x = finite_f32("subsector X", point.x)?;
        let map_y = finite_f32("subsector Y", point.y)?;
        mesh.vertices.push(SceneVertex {
            position: Vec3::new(x, drawn.initial_height as f32, -map_y),
            uv: drawn
                .own_sky
                .map_or([x / 64.0, -map_y / 64.0], |sky| sky.offsets),
            height: drawn.height,
            texture_anchor: None,
            masked: None,
            light: VertexLight {
                sector: drawn.light_sector,
                colormap: drawn.colormap,
                surface: drawn.surface,
            },
            owner: SurfaceOwner::Subsector(drawn.subsector),
            scroll,
        });
    }
    let first_index = to_index(mesh.indices.len())?;
    for index in 1..polygon.len().saturating_sub(1) {
        let middle = base + to_index(index)?;
        let last = middle + 1;
        if plane.kind == PlaneKind::Ceiling {
            mesh.indices.extend([base, last, middle]);
        } else {
            mesh.indices.extend([base, middle, last]);
        }
    }
    let material = mesh.material_index(drawn.material);
    mesh.push_batch(material, first_index)
}
