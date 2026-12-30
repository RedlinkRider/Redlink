//! Accounts for every floor, ceiling and wall in the scene of a map.
//!
//! What must be drawn comes from the map and the original's rules, not from
//! the scene builder's own steps, so that the audit doesn't repeat its
//! mistakes.

mod polygon;
mod walls;

use std::fmt;
use std::io::Write;

use redlink_definitions::{MapNode, MapNodeChild, MapVertex};
use redlink_engine::{LevelOptions, MapPoint, RuntimeLevel, movable_sectors};
use redlink_render::mesh::{MapScene, PlaneKind, SurfaceOwner, WaterView};
use redlink_resources::{DecodedMap, LumpName, ResourceStore};

use self::polygon::{
    Bounds, Polygon, centroid, doubled_area, left_of, split_by_wall,
    wide_enough, without,
};
use self::walls::{SKY_FLAT, WallFinding, WallMap, WallReport};
use crate::DevToolError;
use crate::level::{LevelScene, load_level_scene};
use crate::view_coverage::sector_toward;

/// Why a floor, a ceiling or a wall is missing somewhere.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Reason {
    /// Nothing accounts for the gap.
    Unexplained,
    /// No node leads to the subsector, so the original never draws it.
    Unreachable,
    /// The nodes leave the subsector no room to speak of.
    NoArea,
    /// All of its room is behind one-sided walls.
    OutsideMap,
    /// The planes of other subsectors cover all of it.
    CoveredByOthers,
    /// The sector has no flat there: `-`, for which the original stops with
    /// an error.
    NoFlat,
    /// The line side has no texture for the wall, or an undefined one.
    NoTexture,
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unexplained => "unexplained",
            Self::Unreachable => "unreachable",
            Self::NoArea => "no area",
            Self::OutsideMap => "outside the map",
            Self::CoveredByOthers => "covered by others",
            Self::NoFlat => "no flat",
            Self::NoTexture => "no texture",
        })
    }
}

/// A subsector without a plane of one kind, or with a gap in it.
#[derive(Clone, Debug, PartialEq)]
struct Finding {
    subsector: usize,
    kind: PlaneKind,
    reason: Reason,
    /// Square map units inside the map that the subsector's own planes leave
    /// open; for an unexplained gap, only what no other plane covers.
    area: f64,
    /// A spot in the largest part of that, or else in the subsector.
    at: Option<MapVertex>,
}

/// A triangle of a floor or ceiling in map coordinates.
#[derive(Clone, Debug)]
struct PlaneTriangle {
    subsector: usize,
    kind: PlaneKind,
    corners: Polygon,
}

/// Lists every floor, ceiling and wall of `maps` that is missing, wholly or
/// in part, and why.
///
/// # Errors
///
/// Fails when a gap is unexplained or a map can't be loaded, after the report
/// is written.
pub fn write_geometry_audit(
    resources: &ResourceStore,
    maps: &[LumpName],
    options: LevelOptions,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    let (mut subsectors, mut walls, mut explained) = (0, 0, 0);
    let (mut unexplained, mut failed_maps) = (0, 0);
    writeln!(output, "map\telement\tpart\treason\tarea\tat")?;
    for map in maps {
        let name = map.as_str();
        let level = match load_level_scene(resources, *map, options) {
            Ok(level) => level,
            Err(error) => {
                failed_maps += 1;
                writeln!(output, "{name}\tfailed\t{error}")?;
                continue;
            }
        };
        let (map, scene) = (&level.loaded.map, &level.scene);
        subsectors += map.subsectors().len();
        let mut count = |reason| match reason {
            Reason::Unexplained => unexplained += 1,
            _ => explained += 1,
        };
        let outside = |point| is_outside(&level.loaded.level, point);
        for finding in audit_map(map, scene, outside) {
            count(finding.reason);
            write_finding(name, &finding, &mut output)?;
        }
        let report = audit_walls(&level);
        walls += report.checked;
        for finding in report.findings {
            count(finding.reason);
            write_wall_finding(name, &finding, &mut output)?;
        }
    }
    writeln!(
        output,
        "{subsectors} subsectors and {walls} wall parts on {} maps; surfaces \
         missing: {explained} explained, {unexplained} unexplained; maps not loaded: {failed_maps}",
        maps.len()
    )?;
    if unexplained == 0 && failed_maps == 0 {
        Ok(())
    } else {
        Err(DevToolError::GeometryAudit { unexplained, failed_maps })
    }
}

/// Whether `point` lies outside every sector, by most of the directions asked.
/// They are slanted, since a line through the corners of walls tells little.
fn is_outside(level: &RuntimeLevel, point: MapVertex) -> bool {
    const DIRECTIONS: [(f64, f64); 5] = [
        (0.93, 0.31),
        (-0.05, 0.97),
        (-0.89, 0.27),
        (-0.61, -0.83),
        (0.53, -0.79),
    ];
    let point = MapPoint { x: point.x, y: point.y };
    let inside = DIRECTIONS
        .into_iter()
        .filter(|direction| sector_toward(level, point, *direction));
    inside.count() * 2 < DIRECTIONS.len()
}

fn write_finding(
    map: &str,
    finding: &Finding,
    output: &mut impl Write,
) -> Result<(), DevToolError> {
    let plane = match finding.kind {
        PlaneKind::Floor => "floor",
        PlaneKind::Ceiling => "ceiling",
    };
    let at = finding.at.map_or_else(
        || "-".to_owned(),
        |at| format!("{:.1},{:.1}", at.x, at.y),
    );
    writeln!(
        output,
        "{map}\tsubsector {}\t{plane}\t{}\t{:.1}\t{at}",
        finding.subsector, finding.reason, finding.area
    )?;
    Ok(())
}

fn write_wall_finding(
    map: &str,
    finding: &WallFinding,
    output: &mut impl Write,
) -> Result<(), DevToolError> {
    let side = if finding.side == 0 { "front" } else { "back" };
    let moved = if finding.moved { " once moved" } else { "" };
    let (at, height) = finding.at;
    writeln!(
        output,
        "{map}\tline {} {side}\t{}{moved}\t{}\t{:.1}\t{:.1},{:.1},{height:.1}",
        finding.line, finding.part, finding.reason, finding.area, at.x, at.y
    )?;
    Ok(())
}

fn audit_walls(level: &LevelScene) -> WallReport {
    let (loaded, scene) = (&level.loaded, &level.scene);
    let moving = movable_sectors(&loaded.level);
    let water = loaded
        .level
        .deep_water()
        .map(|(sector, control)| (sector.index(), control.index()))
        .collect();
    let mut walls = WallMap::new(&loaded.map, moving, water);
    // Every sky hides walls alike, so give all of them the same flat.
    let sky = LumpName::parse(SKY_FLAT).ok();
    for sector in &mut walls.sectors {
        if sector.ceiling_flat.is_some_and(|flat| scene.is_sky_flat(flat)) {
            sector.ceiling_flat = sky;
        }
    }
    walls.audit(
        (&scene.vertices, &scene.indices),
        |name| loaded.textures.height(name).map(f64::from),
        |heights| {
            scene.add_deep_water(WaterView::Between, heights, &mut Vec::new());
        },
    )
}

fn audit_map(
    map: &DecodedMap,
    scene: &MapScene,
    outside: impl Fn(MapVertex) -> bool,
) -> Vec<Finding> {
    let vertices: Vec<_> = map.vertices().collect();
    let nodes: Vec<_> = map.nodes().collect();
    let walls: Vec<_> = map
        .linedefs()
        .filter(|line| line.front.is_none() || line.back.is_none())
        .filter_map(|line| {
            Some([*vertices.get(line.start)?, *vertices.get(line.end)?])
        })
        .collect();
    let cells = leaf_cells(&nodes, &vertices, map.subsectors().len());
    let mut findings =
        audit_planes(&cells, &walls, &plane_triangles(scene), outside);
    explain_missing_flats(&mut findings, &leaf_flats(map));
    findings
}

/// The floor and ceiling flat of each subsector's sector, which is that of
/// its first seg. Source: `P_GroupLines`.
fn leaf_flats(map: &DecodedMap) -> Vec<Option<[Option<LumpName>; 2]>> {
    let lines: Vec<_> = map.linedefs().collect();
    let sides: Vec<_> = map.sidedefs().collect();
    let sectors: Vec<_> = map.sectors().collect();
    let segs: Vec<_> = map.segs().collect();
    map.subsectors()
        .map(|subsector| {
            let seg = segs.get(subsector.first_seg)?;
            let line = lines.get(seg.linedef?)?;
            let side = if seg.direction == 0 { line.front } else { line.back };
            let sector = sectors.get(sides.get(side?)?.sector)?;
            Some([sector.floor_flat, sector.ceiling_flat])
        })
        .collect()
}

fn explain_missing_flats(
    findings: &mut [Finding],
    flats: &[Option<[Option<LumpName>; 2]>],
) {
    for finding in findings {
        let Some(&Some([floor, ceiling])) = flats.get(finding.subsector) else {
            continue;
        };
        let flat = match finding.kind {
            PlaneKind::Floor => floor,
            PlaneKind::Ceiling => ceiling,
        };
        if finding.reason == Reason::Unexplained && flat.is_none() {
            finding.reason = Reason::NoFlat;
        }
    }
}

/// The floors and ceilings the finished scene draws.
fn plane_triangles(scene: &MapScene) -> Vec<PlaneTriangle> {
    let (triangles, _) = scene.indices.as_chunks::<3>();
    triangles
        .iter()
        .filter_map(|triangle| {
            let mut corners = Vec::with_capacity(3);
            let mut plane = None;
            for index in triangle {
                let vertex = scene.vertices.get(*index as usize)?;
                let SurfaceOwner::Subsector(subsector) = vertex.owner else {
                    return None;
                };
                plane = Some((subsector, vertex.height.plane.kind));
                corners.push(MapVertex {
                    x: f64::from(vertex.position.x),
                    y: -f64::from(vertex.position.z),
                });
            }
            if doubled_area(&corners) < 0.0 {
                corners.reverse();
            }
            let (subsector, kind) = plane?;
            Some(PlaneTriangle { subsector, kind, corners })
        })
        .collect()
}

/// The part of the map's bounds that the nodes leave each subsector.
fn leaf_cells(
    nodes: &[MapNode],
    vertices: &[MapVertex],
    subsectors: usize,
) -> Vec<Option<Polygon>> {
    let mut cells = vec![None; subsectors];
    let Some(bounds) = Bounds::of(vertices) else { return cells };
    let root = nodes
        .len()
        .checked_sub(1)
        .map_or(MapNodeChild::Subsector(0), MapNodeChild::Node);
    let mut pending = vec![(root, bounds.corners())];
    // A node is reached once, unless the nodes form a cycle.
    let mut reached = vec![false; nodes.len()];
    while let Some((child, cell)) = pending.pop() {
        match child {
            MapNodeChild::Subsector(index) => {
                if let Some(slot) = cells.get_mut(index) {
                    *slot = Some(cell);
                }
            }
            MapNodeChild::Node(index) => {
                let (Some(node), Some(reached)) =
                    (nodes.get(index), reached.get_mut(index))
                else {
                    continue;
                };
                if std::mem::replace(reached, true) {
                    continue;
                }
                let start =
                    MapVertex { x: f64::from(node.x), y: f64::from(node.y) };
                let end = MapVertex {
                    x: start.x + f64::from(node.dx),
                    y: start.y + f64::from(node.dy),
                };
                pending.push((node.left, left_of(&cell, start, end)));
                pending.push((node.right, left_of(&cell, end, start)));
            }
        }
    }
    cells
}

/// Finds the subsectors that lack a plane, wholly or in part. `walls` are the
/// one-sided lines, and `outside` tells whether a point lies outside the map.
fn audit_planes(
    cells: &[Option<Polygon>],
    walls: &[[MapVertex; 2]],
    triangles: &[PlaneTriangle],
    outside: impl Fn(MapVertex) -> bool,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for kind in [PlaneKind::Floor, PlaneKind::Ceiling] {
        let drawn: Vec<_> = triangles
            .iter()
            .filter(|triangle| triangle.kind == kind)
            .map(|triangle| (triangle, Bounds::of(&triangle.corners)))
            .collect();
        let mut own = vec![Vec::new(); cells.len()];
        for (triangle, _) in &drawn {
            if let Some(own) = own.get_mut(triangle.subsector) {
                own.push(&triangle.corners);
            }
        }
        for (subsector, (cell, own)) in cells.iter().zip(&own).enumerate() {
            let finding = |reason, area, at| Finding {
                subsector,
                kind,
                reason,
                area,
                at,
            };
            let Some(cell) = cell else {
                findings.push(finding(Reason::Unreachable, 0.0, None));
                continue;
            };
            let mut left = vec![cell.clone()];
            for triangle in own {
                left = without(left, triangle);
            }
            left = wide_enough(left);
            if left.is_empty() {
                if own.is_empty() {
                    let at = Some(centroid(cell));
                    findings.push(finding(Reason::NoArea, 0.0, at));
                }
                continue;
            }
            // Parts outside the map need no plane; walls separate them.
            for [start, end] in walls {
                left = split_by_wall(left, *start, *end);
            }
            left.retain(|part| !outside(centroid(part)));
            left = wide_enough(left);
            if left.is_empty() {
                if own.is_empty() {
                    let at = Some(centroid(cell));
                    findings.push(finding(Reason::OutsideMap, 0.0, at));
                }
                continue;
            }
            let missing = left.clone();
            for (triangle, bounds) in &drawn {
                let near = |part: &Polygon| {
                    Bounds::of(part)
                        .zip(*bounds)
                        .is_some_and(|(a, b)| a.overlaps(b))
                };
                if left.iter().any(near) {
                    left = without(left, &triangle.corners);
                }
            }
            left = wide_enough(left);
            let reason = match (left.is_empty(), own.is_empty()) {
                (false, _) => Reason::Unexplained,
                (true, true) => Reason::CoveredByOthers,
                (true, false) => continue,
            };
            let parts = if left.is_empty() { &missing } else { &left };
            let area = parts.iter().map(|part| doubled_area(part)).sum::<f64>();
            let largest = parts
                .iter()
                .max_by(|a, b| doubled_area(a).total_cmp(&doubled_area(b)));
            let at = largest.map(|part| centroid(part));
            findings.push(finding(reason, area / 2.0, at));
        }
    }
    findings
}

#[cfg(test)]
mod tests;
