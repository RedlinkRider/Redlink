use super::line_grid::LineGrid;
use redlink_resources::{
    DecodedMap, MapLinedef, MapNode, MapNodeChild, MapSeg, MapVertex,
    resolve_base_subsector_sector,
};
use std::collections::HashMap;

/// Reconstructs a subsector boundary from its ordered BSP segs.
///
/// A closed run is already sufficient. Runs with implicit BSP partition edges
/// are left to [`bsp_cell_polygons`] instead of being bridged with a convex hull.
pub(crate) fn subsector_polygon(
    segs: &[MapSeg],
    vertices: &[MapVertex],
) -> Option<Vec<MapVertex>> {
    let first = segs.first()?;
    let mut polygon = Vec::with_capacity(segs.len());
    polygon.push(*vertices.get(first.start)?);
    let mut expected = first.end;

    for seg in segs.iter().skip(1) {
        if seg.start != expected {
            return None;
        }
        polygon.push(*vertices.get(seg.start)?);
        expected = seg.end;
    }

    (expected == first.start
        && polygon.len() >= 3
        && polygon_area(&polygon) > 0.01)
        .then_some(polygon)
}

/// A leaf's plane as convex pieces: its own, and those its SEGs don't face,
/// drawn with the sector of the nearest SEG that does.
///
/// The original marks a leaf's planes only in the columns of its own walls;
/// elsewhere the plane of the wall behind shows, as where a node builder
/// leaves a sliver of one sector across another's floor.
#[derive(Clone, Debug, Default)]
pub(crate) struct LeafPlanes {
    pub(crate) own: Vec<Vec<MapVertex>>,
    pub(crate) handed: Vec<(usize, Vec<MapVertex>)>,
}

/// Reconstructs bounded leaves from BSP partitions and explicit seg boundaries,
/// as convex pieces; a rejected leaf has none.
pub(crate) fn bsp_cell_polygons(
    map: &DecodedMap,
    vertices: &[MapVertex],
) -> Vec<LeafPlanes> {
    let segs: Vec<_> = map.segs().collect();
    let subsectors: Vec<_> = map.subsectors().collect();
    let mut polygons = vec![LeafPlanes::default(); subsectors.len()];
    let mut cells = vec![None; subsectors.len()];
    let (map_min_x, map_max_x, map_min_y, map_max_y) = vertices.iter().fold(
        (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY),
        |(min_x, max_x, min_y, max_y), vertex| {
            (
                min_x.min(vertex.x),
                max_x.max(vertex.x),
                min_y.min(vertex.y),
                max_y.max(vertex.y),
            )
        },
    );
    if !map_min_x.is_finite() {
        return polygons;
    }
    let margin = (map_max_x - map_min_x).max(map_max_y - map_min_y).max(1.0);
    let seed_min_x = map_min_x - margin;
    let seed_max_x = map_max_x + margin;
    let seed_min_y = map_min_y - margin;
    let seed_max_y = map_max_y + margin;
    let seed = vec![
        MapVertex { x: seed_min_x, y: seed_min_y },
        MapVertex { x: seed_max_x, y: seed_min_y },
        MapVertex { x: seed_max_x, y: seed_max_y },
        MapVertex { x: seed_min_x, y: seed_max_y },
    ];
    let lines: Vec<_> = map.linedefs().collect();
    let mut nodes: Vec<_> = map.nodes().collect();
    repair_bsp_partitions(&mut nodes, &segs, &lines, vertices);
    // Without nodes, classic Doom draws subsector 0 as the whole map.
    let root = nodes
        .len()
        .checked_sub(1)
        .map_or(MapNodeChild::Subsector(0), MapNodeChild::Node);
    split_bsp_cells(&nodes, root, seed, &mut cells);
    let walls = one_sided_walls(&lines, vertices);
    let sidedefs: Vec<_> = map.sidedefs().collect();
    let leaf_segs = |subsector: &redlink_resources::MapSubsector| {
        segs.get(
            subsector.first_seg
                ..subsector.first_seg.checked_add(subsector.seg_count)?,
        )
    };
    let sectors: Vec<_> = subsectors
        .iter()
        .map(|subsector| {
            let (sector, _) = resolve_base_subsector_sector(
                leaf_segs(subsector)?,
                &lines,
                &sidedefs,
            )?;
            Some(sector)
        })
        .collect();

    let facing = segs
        .iter()
        .filter_map(|seg| {
            let line = lines.get(seg.linedef?)?;
            let (side, start, end) = match seg.direction {
                0 => (line.front?, line.start, line.end),
                1 => (line.back?, line.end, line.start),
                _ => return None,
            };
            Some((
                sidedefs.get(side)?.sector,
                (*vertices.get(start)?, *vertices.get(end)?),
                (*vertices.get(seg.start)?, *vertices.get(seg.end)?),
            ))
        })
        .collect();
    let facing = FacingSegs::new(facing);
    for (leaf, ((subsector, polygon), cell)) in
        subsectors.iter().zip(&mut polygons).zip(cells).enumerate()
    {
        let Some(leaf_segs) = leaf_segs(subsector) else {
            continue;
        };
        let Some(cell) = cell else {
            continue;
        };
        let boundaries: Option<Vec<_>> = leaf_segs
            .iter()
            .map(|seg| {
                let (start, end) = seg
                    .linedef
                    .and_then(|line_index| lines.get(line_index))
                    .and_then(|line| match seg.direction {
                        0 => Some((line.start, line.end)),
                        1 => Some((line.end, line.start)),
                        _ => None,
                    })
                    .unwrap_or((seg.start, seg.end));
                Some((*vertices.get(start)?, *vertices.get(end)?))
            })
            .collect();
        let Some(boundaries) = boundaries else { continue };
        let ends: Option<Vec<_>> = leaf_segs
            .iter()
            .map(|seg| {
                Some((*vertices.get(seg.start)?, *vertices.get(seg.end)?))
            })
            .collect();
        let Some(ends) = ends else { continue };
        let mut pieces = vec![cell];
        for group in reflex_groups(leaf_segs, &boundaries) {
            let lines =
                cut_lines(&group, leaf_segs, &boundaries, &ends, &walls);
            pieces = parts_in_front(&pieces, &lines);
        }
        let touches_seed = |piece: &Vec<MapVertex>| {
            piece.iter().any(|point| {
                point.x == seed_min_x
                    || point.x == seed_max_x
                    || point.y == seed_min_y
                    || point.y == seed_max_y
            })
        };
        pieces.retain(|piece| has_area(piece) && !touches_seed(piece));
        let strips: Vec<_> =
            boundaries.iter().zip(&ends).filter_map(facing_strip).collect();
        let across = |part: &[MapVertex]| {
            let other = facing.nearest_sector(centroid(part))?;
            (sectors.get(leaf).copied().flatten() != Some(other))
                .then_some(other)
        };
        for piece in pieces {
            let (mut own, unfaced) = split_by_strips(&piece, &strips);
            let mut handed = Vec::new();
            for part in unfaced {
                match across(&part) {
                    Some(sector) => handed.push((sector, part)),
                    None => own.push(part),
                }
            }
            if handed.is_empty() {
                own = vec![piece];
            }
            for piece in &mut own {
                reach_seg_ends(piece, &ends);
            }
            polygon.own.extend(own);
            polygon.handed.extend(handed);
        }
    }
    polygons
}

type Boundary = (MapVertex, MapVertex);

/// Lines around the part of a plane in front of a SEG, each facing out.
fn facing_strip(
    (line, (start, end)): (&Boundary, &Boundary),
) -> Option<[Boundary; 3]> {
    let (dx, dy) = (line.1.x - line.0.x, line.1.y - line.0.y);
    (dx != 0.0 || dy != 0.0).then_some([
        (line.1, line.0),
        (*start, MapVertex { x: start.x + dy, y: start.y - dx }),
        (*end, MapVertex { x: end.x - dy, y: end.y + dx }),
    ])
}

/// Splits a convex piece into the convex parts in front of some SEG and those
/// in front of none.
fn split_by_strips(
    piece: &[MapVertex],
    strips: &[[Boundary; 3]],
) -> (Vec<Vec<MapVertex>>, Vec<Vec<MapVertex>>) {
    let mut faced = Vec::new();
    let mut unfaced = vec![piece.to_vec()];
    for strip in strips {
        let mut rest = Vec::new();
        for part in unfaced {
            let mut inside = strip.iter().fold(part.clone(), |part, (a, b)| {
                clip_polygon_to_line(&part, *a, b.x - a.x, b.y - a.y, false)
            });
            remove_coincident_vertices(&mut inside);
            faced.push(inside);
            rest.extend(front_of_any(&part, strip));
        }
        rest.retain(|part| polygon_is_strictly_convex(part));
        unfaced = rest;
    }
    faced.retain(|part| polygon_is_strictly_convex(part));
    (faced, unfaced)
}

/// A SEG as the sector it faces, its line and its ends.
type Facing = (usize, Boundary, Boundary);

/// The SEGs a map's leaves can be handed the sectors of.
struct FacingSegs {
    segs: Vec<Facing>,
    grid: LineGrid,
}

impl FacingSegs {
    fn new(segs: Vec<Facing>) -> Self {
        let grid = LineGrid::new(segs.iter().map(|(_, _, ends)| *ends));
        Self { segs, grid }
    }

    /// Sector of the nearest SEG with `point` in front of its span. A SEG that
    /// faces `point` on the way there is nearer, and gives its sector instead.
    fn nearest_sector(&self, point: MapVertex) -> Option<usize> {
        let (_, sector, foot) = self.grid.reaches(point).find_map(|reach| {
            let corner =
                |reach| MapVertex { x: point.x + reach, y: point.y + reach };
            self.grid
                .in_box_around([corner(-reach), corner(reach)])
                .into_iter()
                .filter_map(|index| foot_on(point, self.segs.get(index)?))
                .min_by(|first, second| first.0.total_cmp(&second.0))
                .filter(|(distance, ..)| *distance <= reach)
        })?;
        let crossing = |(sector, line, ends): &Facing| {
            let (dx, dy) = (line.1.x - line.0.x, line.1.y - line.0.y);
            let near = side(point, line.0, dx, dy);
            (near > 0.0 && segments_cross((point, foot), *ends))
                .then(|| (near / (near - side(foot, line.0, dx, dy)), *sector))
        };
        Some(
            self.grid
                .along(point, foot)
                .into_iter()
                .filter_map(|index| crossing(self.segs.get(index)?))
                .min_by(|first, second| first.0.total_cmp(&second.0))
                .map_or(sector, |(_, crossed)| crossed),
        )
    }
}

/// Distance from `point` to the line of a SEG with `point` in front of its
/// span, the SEG's sector and the nearest point on the line.
fn foot_on(
    point: MapVertex,
    (sector, line, (start, end)): &Facing,
) -> Option<(f64, usize, MapVertex)> {
    let (dx, dy) = (line.1.x - line.0.x, line.1.y - line.0.y);
    let length = dx.hypot(dy);
    let along = |at: &MapVertex| (point.x - at.x) * dx + (point.y - at.y) * dy;
    let distance = side(point, line.0, dx, dy) / length;
    let foot = MapVertex {
        x: point.x - dy / length * distance,
        y: point.y + dx / length * distance,
    };
    (length > 0.0
        && distance >= 0.0
        && along(start) >= 0.0
        && along(end) <= 0.0)
        .then_some((distance, *sector, foot))
}

/// Whether two segments cross at a point inside both.
pub(super) fn segments_cross(first: Boundary, second: Boundary) -> bool {
    let turn = |(a, b): Boundary, point: MapVertex| {
        side(point, a, b.x - a.x, b.y - a.y)
    };
    let opposite = |x: f64, y: f64| x * y < 0.0;
    opposite(turn(first, second.0), turn(first, second.1))
        && opposite(turn(second, first.0), turn(second, first.1))
}

/// A convex polygon's centroid.
fn centroid(polygon: &[MapVertex]) -> MapVertex {
    let count = polygon.len().max(1) as f64;
    let (x, y) = polygon
        .iter()
        .fold((0.0, 0.0), |(x, y), point| (x + point.x, y + point.y));
    MapVertex { x: x / count, y: y / count }
}

/// Groups a leaf's SEG lines so that the plane is the intersection over
/// groups of what lies in front of any line of a group.
///
/// Classic Doom draws a leaf's planes in front of its SEGs. Where one SEG
/// ends at the next one's start and turns left or back, as around the corner
/// of a pillar standing in the leaf, the leaf is not convex there: the plane
/// lies in front of either SEG. Every other SEG bounds the leaf on its own.
fn reflex_groups(segs: &[MapSeg], boundaries: &[Boundary]) -> Vec<Vec<usize>> {
    let mut group: Vec<usize> = (0..segs.len()).collect();
    let root = |group: &[usize], mut index: usize| {
        while group.get(index).is_some_and(|parent| *parent != index) {
            index = group.get(index).copied().unwrap_or(index);
        }
        index
    };
    for (first, seg) in segs.iter().enumerate() {
        for (second, next) in segs.iter().enumerate() {
            let (Some(a), Some(b)) =
                (boundaries.get(first), boundaries.get(second))
            else {
                continue;
            };
            let (a_dx, a_dy) = (a.1.x - a.0.x, a.1.y - a.0.y);
            let (b_dx, b_dy) = (b.1.x - b.0.x, b.1.y - b.0.y);
            let turn = a_dx * b_dy - a_dy * b_dx;
            let back = turn == 0.0 && a_dx * b_dx + a_dy * b_dy < 0.0;
            if first != second && seg.end == next.start && (turn > 0.0 || back)
            {
                let (a, b) = (root(&group, first), root(&group, second));
                if let Some(parent) = group.get_mut(a) {
                    *parent = b;
                }
            }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for index in 0..boundaries.len() {
        let key = root(&group, index);
        match groups.iter_mut().find(|(root, _)| *root == key) {
            Some((_, members)) => members.push(index),
            None => groups.push((key, vec![index])),
        }
    }
    groups.into_iter().map(|(_, members)| members).collect()
}

/// Farthest a SEG end may lie outside its leaf's plane for the plane to be
/// stretched to it.
const MAX_SEG_END_GAP: f64 = 2.0;

/// Stretches a convex piece to the SEG ends just outside it.
///
/// A partition may run up to a unit or so in front of a SEG: a node builder
/// splits along a neighbouring line that bends slightly at a shared vertex,
/// or rounds a split vertex. The original draws the plane out to its walls,
/// so the strip between them shows no gap there.
fn reach_seg_ends(piece: &mut Vec<MapVertex>, ends: &[Boundary]) {
    let winding = signed_area(piece).signum();
    // Distance outside the piece, as the largest outward edge distance.
    let gap = |point: MapVertex| {
        piece
            .iter()
            .zip(piece.iter().cycle().skip(1))
            .filter_map(|(a, b)| {
                let length = (b.x - a.x).hypot(b.y - a.y);
                (length > 0.0).then(|| {
                    side(point, *a, b.x - a.x, b.y - a.y) / length * winding
                })
            })
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let extra: Vec<_> = ends
        .iter()
        .flat_map(|(start, end)| [*start, *end])
        .filter(|point| (1.0e-6..=MAX_SEG_END_GAP).contains(&gap(*point)))
        .collect();
    if extra.is_empty() {
        return;
    }
    let mut hull = convex_hull(piece.iter().copied().chain(extra).collect());
    if signed_area(&hull).signum() != winding {
        hull.reverse();
    }
    *piece = hull;
}

/// Twice the signed area: positive counterclockwise.
fn signed_area(polygon: &[MapVertex]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum()
}

/// Counterclockwise convex hull, without collinear points.
fn convex_hull(mut points: Vec<MapVertex>) -> Vec<MapVertex> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    let turns_left = |chain: &[MapVertex], point: MapVertex| match chain {
        [.., o, a] => {
            (a.x - o.x) * (point.y - o.y) - (a.y - o.y) * (point.x - o.x) > 0.0
        }
        _ => true,
    };
    let half = |ordered: &mut dyn Iterator<Item = MapVertex>| {
        let mut chain: Vec<MapVertex> = Vec::new();
        for point in ordered {
            while !turns_left(&chain, point) {
                chain.pop();
            }
            chain.push(point);
        }
        chain.pop();
        chain
    };
    let mut hull = half(&mut points.iter().copied());
    hull.extend(half(&mut points.iter().rev().copied()));
    hull
}

/// One-sided linedefs at each vertex: line index and direction.
type Walls = HashMap<usize, Vec<(usize, f64, f64)>>;

/// Cosine of the largest bend at which a wall still goes straight on.
const STRAIGHT_ON: f64 = 0.985;

fn one_sided_walls(lines: &[MapLinedef], vertices: &[MapVertex]) -> Walls {
    let mut walls = Walls::new();
    for (index, line) in lines.iter().enumerate() {
        let (Some(start), Some(end), None) =
            (vertices.get(line.start), vertices.get(line.end), line.back)
        else {
            continue;
        };
        let direction = (index, end.x - start.x, end.y - start.y);
        for vertex in [line.start, line.end] {
            walls.entry(vertex).or_default().push(direction);
        }
    }
    walls
}

/// Lines whose fronts together keep a group's part of the leaf.
///
/// A SEG cuts away only what lies behind it. Where neither another SEG of
/// the leaf nor a straight continuation of its wall goes on from one of its
/// ends, the cut stops at the perpendicular through that end: rounded
/// vertices can tilt a short SEG off its cell's edge, and its whole line
/// would shave a sliver off the floor far away.
fn cut_lines(
    group: &[usize],
    segs: &[MapSeg],
    boundaries: &[Boundary],
    ends: &[Boundary],
    walls: &Walls,
) -> Vec<Boundary> {
    let mut lines = Vec::new();
    for &index in group {
        let (Some(seg), Some(line), Some((start, end))) =
            (segs.get(index), boundaries.get(index), ends.get(index))
        else {
            continue;
        };
        lines.push(*line);
        let (dx, dy) = (line.1.x - line.0.x, line.1.y - line.0.y);
        let wall_goes_on = |vertex: usize| {
            walls.get(&vertex).is_some_and(|others| {
                others.iter().any(|&(other, other_dx, other_dy)| {
                    let dot = dx * other_dx + dy * other_dy;
                    let lengths = dx.hypot(dy) * other_dx.hypot(other_dy);
                    Some(other) != seg.linedef
                        && dot.abs() >= STRAIGHT_ON * lengths
                })
            })
        };
        if !segs.iter().any(|other| other.end == seg.start)
            && !wall_goes_on(seg.start)
        {
            let ahead = MapVertex { x: start.x + dy, y: start.y - dx };
            lines.push((*start, ahead));
        }
        if !segs.iter().any(|other| other.start == seg.end)
            && !wall_goes_on(seg.end)
        {
            let beyond = MapVertex { x: end.x - dy, y: end.y + dx };
            lines.push((*end, beyond));
        }
    }
    lines
}

/// The parts of `pieces` in front of any of `lines`, without empty ones,
/// which would multiply with every group of a leaf's SEGs.
fn parts_in_front(
    pieces: &[Vec<MapVertex>],
    lines: &[Boundary],
) -> Vec<Vec<MapVertex>> {
    pieces
        .iter()
        .flat_map(|piece| front_of_any(piece, lines))
        .filter(|piece| has_area(piece))
        .collect()
}

fn has_area(piece: &[MapVertex]) -> bool {
    piece.len() >= 3 && polygon_area(piece) > 0.01
}

/// Splits the part of a convex polygon in front of any of `lines` into
/// disjoint convex pieces: in front of the first line, behind it and in
/// front of the second, and so on.
fn front_of_any(
    polygon: &[MapVertex],
    lines: &[Boundary],
) -> Vec<Vec<MapVertex>> {
    let mut pieces = Vec::new();
    let mut rest = polygon.to_vec();
    for (start, end) in lines {
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let mut piece = clip_polygon_to_line(&rest, *start, dx, dy, true);
        remove_coincident_vertices(&mut piece);
        pieces.push(piece);
        rest = clip_polygon_to_line(&rest, *start, dx, dy, false);
    }
    pieces
}

/// Splits a convex polygon by the line through `start` and `end` where that
/// segment runs through it.
pub(crate) fn split_by_line(
    polygon: &[MapVertex],
    start: MapVertex,
    end: MapVertex,
) -> Vec<Vec<MapVertex>> {
    let apart = |axis: fn(&MapVertex) -> f64| {
        let (low, high) =
            (axis(&start).min(axis(&end)), axis(&start).max(axis(&end)));
        polygon.iter().all(|point| axis(point) < low)
            || polygon.iter().all(|point| axis(point) > high)
    };
    if apart(|point| point.x) || apart(|point| point.y) {
        return vec![polygon.to_vec()];
    }
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let cut = |positive| {
        let mut part = clip_polygon_to_line(polygon, start, dx, dy, positive);
        remove_coincident_vertices(&mut part);
        part
    };
    let parts = [cut(true), cut(false)];
    // The stretch of the line inside the polygon, as distances along it.
    let crosses = || {
        let along = |point: &MapVertex| {
            (point.x - start.x) * dx + (point.y - start.y) * dy
        };
        let [first, _] = &parts;
        let on_line = first.iter().filter(|point| {
            side(**point, start, dx, dy).abs() <= 1.0e-6 * dx.hypot(dy)
        });
        let (low, high) = on_line
            .map(along)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            });
        high.min(dx * dx + dy * dy) - low.max(0.0) > 1.0e-6
    };
    if parts.iter().all(|part| polygon_is_strictly_convex(part)) && crosses() {
        parts.into()
    } else {
        vec![polygon.to_vec()]
    }
}

/// Maximum offset allowed when a partition's rounded SEG endpoints identify
/// their authored linedef carrier.
const MAX_CARRIER_OFFSET: f64 = 1.42;

/// Maps one rounded SEG endpoint and its canonical direction to the authored
/// linedef that generated it. Conflicting carriers are deliberately ambiguous.
type CarrierKey = (i64, i64, i64, i64);

/// Replaces a rounded partition with an authored linedef only when a SEG
/// endpoint and direction identify one unambiguous carrier.
fn repair_bsp_partitions(
    nodes: &mut [MapNode],
    segs: &[MapSeg],
    lines: &[MapLinedef],
    vertices: &[MapVertex],
) {
    let mut support = HashMap::<CarrierKey, Option<usize>>::new();
    for seg in segs {
        let Some(line_index) = seg.linedef.filter(|index| *index < lines.len())
        else {
            // Minisegs have no authored carrier.
            continue;
        };
        let (Some(start), Some(end)) =
            (vertices.get(seg.start), vertices.get(seg.end))
        else {
            continue;
        };
        let (Some(start), Some(end)) =
            (integer_point(*start), integer_point(*end))
        else {
            // Preserve fractional vertices for formats with different node
            // semantics; the exact carrier index is for classic Doom data.
            continue;
        };
        let Some(direction) =
            canonical_direction(end.0 - start.0, end.1 - start.1)
        else {
            continue;
        };
        for point in [start, end] {
            let key = (point.0, point.1, direction.0, direction.1);
            support
                .entry(key)
                .and_modify(|carrier| {
                    if carrier.is_some_and(|existing| existing != line_index) {
                        *carrier = None;
                    }
                })
                .or_insert(Some(line_index));
        }
    }

    for node in nodes {
        let Some(direction) =
            canonical_direction(i64::from(node.dx), i64::from(node.dy))
        else {
            continue;
        };
        let start = (i64::from(node.x), i64::from(node.y));
        let end = (start.0 + i64::from(node.dx), start.1 + i64::from(node.dy));
        let keys = [
            (start.0, start.1, direction.0, direction.1),
            (end.0, end.1, direction.0, direction.1),
        ];
        let mut carrier = None;
        let mut ambiguous = false;
        for key in keys {
            match support.get(&key) {
                Some(Some(line_index)) => {
                    if carrier.is_some_and(|existing| existing != *line_index) {
                        ambiguous = true;
                    }
                    carrier = Some(*line_index);
                }
                Some(None) => ambiguous = true,
                None => {}
            }
        }
        let Some(line_index) = carrier.filter(|_| !ambiguous) else {
            continue;
        };
        let Some(line) = lines.get(line_index).copied() else {
            continue;
        };
        let (Some(carrier_start), Some(carrier_end)) = (
            vertices.get(line.start).copied(),
            vertices.get(line.end).copied(),
        ) else {
            continue;
        };
        let (Some(carrier_start_i), Some(carrier_end_i)) =
            (integer_point(carrier_start), integer_point(carrier_end))
        else {
            continue;
        };
        let carrier_dx = carrier_end_i.0 - carrier_start_i.0;
        let carrier_dy = carrier_end_i.1 - carrier_start_i.1;
        let carrier_length = (carrier_dx as f64).hypot(carrier_dy as f64);
        let node_length = f64::from(node.dx).hypot(f64::from(node.dy));
        if carrier_length == 0.0 || node_length == 0.0 {
            continue;
        }
        let dot = f64::from(node.dx) * carrier_dx as f64
            + f64::from(node.dy) * carrier_dy as f64;
        let alignment = dot.abs() / (node_length * carrier_length);
        if alignment < 0.98 {
            continue;
        }
        let carrier_origin = MapVertex {
            x: carrier_start_i.0 as f64,
            y: carrier_start_i.1 as f64,
        };
        let distance = |point: (i64, i64)| {
            side(
                MapVertex { x: point.0 as f64, y: point.1 as f64 },
                carrier_origin,
                carrier_dx as f64,
                carrier_dy as f64,
            )
            .abs()
                / carrier_length
        };
        let start_distance = distance(start);
        let end_distance = distance(end);
        if start_distance > MAX_CARRIER_OFFSET
            || end_distance > MAX_CARRIER_OFFSET
            || (start_distance == 0.0 && end_distance == 0.0)
        {
            continue;
        }

        let sign = if dot >= 0.0 { 1 } else { -1 };
        let Some(x) = i32::try_from(carrier_start_i.0).ok() else {
            continue;
        };
        let Some(y) = i32::try_from(carrier_start_i.1).ok() else {
            continue;
        };
        let Some(dx) = i32::try_from(carrier_dx * sign).ok() else {
            continue;
        };
        let Some(dy) = i32::try_from(carrier_dy * sign).ok() else {
            continue;
        };
        node.x = x;
        node.y = y;
        node.dx = dx;
        node.dy = dy;
    }
}

/// Returns integer map coordinates only when a point is exactly integral.
fn integer_point(point: MapVertex) -> Option<(i64, i64)> {
    fn integer(value: f64) -> Option<i64> {
        (value.is_finite()
            && value.fract() == 0.0
            && value >= f64::from(i32::MIN)
            && value <= f64::from(i32::MAX))
        .then_some(value as i64)
    }

    Some((integer(point.x)?, integer(point.y)?))
}

/// Returns an undirected, GCD-reduced direction for integer map coordinates.
fn canonical_direction(dx: i64, dy: i64) -> Option<(i64, i64)> {
    if dx == 0 && dy == 0 {
        return None;
    }
    let (mut x, mut y) = (dx.unsigned_abs(), dy.unsigned_abs());
    while y != 0 {
        (x, y) = (y, x % y);
    }
    let divisor = i64::try_from(x).ok()?;
    let (mut dx, mut dy) = (dx / divisor, dy / divisor);
    if dx < 0 || (dx == 0 && dy < 0) {
        dx = -dx;
        dy = -dy;
    }
    Some((dx, dy))
}

/// Largest separation at which two boundary vertices are the same point.
const COINCIDENT_VERTEX_DISTANCE: f64 = 1.0e-6;

/// Drops boundary vertices that repeat their predecessor.
///
/// Clipping emits a vertex lying exactly on a clip line once as an inside
/// vertex and again as the crossing point, and successive clips recompute
/// the same corner with rounding differences. Enough repeats leave no three
/// consecutive vertices that turn, which makes a sound polygon look
/// degenerate.
fn remove_coincident_vertices(polygon: &mut Vec<MapVertex>) {
    let coincident = |a: &MapVertex, b: &MapVertex| {
        (a.x - b.x).abs() <= COINCIDENT_VERTEX_DISTANCE
            && (a.y - b.y).abs() <= COINCIDENT_VERTEX_DISTANCE
    };
    polygon.dedup_by(|current, previous| coincident(current, previous));
    while polygon.len() > 1
        && polygon
            .first()
            .zip(polygon.last())
            .is_some_and(|(first, last)| coincident(first, last))
    {
        polygon.pop();
    }
}

pub(crate) fn polygon_area(polygon: &[MapVertex]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .take(polygon.len())
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        .abs()
}

/// Returns whether a polygon can be safely triangulated as a convex fan.
pub(crate) fn polygon_is_strictly_convex(polygon: &[MapVertex]) -> bool {
    if polygon.len() < 3
        || polygon
            .iter()
            .any(|point| !point.x.is_finite() || !point.y.is_finite())
    {
        return false;
    }
    let mut winding = None;
    for (previous, current, next) in polygon
        .iter()
        .cycle()
        .zip(polygon.iter().cycle().skip(1))
        .zip(polygon.iter().cycle().skip(2))
        .take(polygon.len())
        .map(|((previous, current), next)| (previous, current, next))
    {
        let turn = (current.x - previous.x) * (next.y - current.y)
            - (current.y - previous.y) * (next.x - current.x);
        if turn.abs() <= 0.000_001 {
            continue;
        }
        let turn_is_positive = turn.is_sign_positive();
        if winding.is_some_and(|expected| expected != turn_is_positive) {
            return false;
        }
        winding = Some(turn_is_positive);
    }
    winding.is_some() && polygon_area(polygon) > 0.01
}

/// Assigns every reachable leaf the part of `polygon` its partitions leave.
///
/// Decoded BSP data is untrusted: it may be arbitrarily deep or reference a
/// node from its own subtree. Traversal therefore uses an explicit stack and
/// splits each node at most once, so it always terminates within the node
/// count.
fn split_bsp_cells(
    nodes: &[redlink_resources::MapNode],
    root: MapNodeChild,
    polygon: Vec<MapVertex>,
    polygons: &mut [Option<Vec<MapVertex>>],
) {
    let mut split = vec![false; nodes.len()];
    let mut pending = vec![(root, polygon)];
    while let Some((child, polygon)) = pending.pop() {
        match child {
            MapNodeChild::Subsector(index) => {
                if let Some(cell) = polygons.get_mut(index) {
                    *cell = Some(polygon);
                }
            }
            MapNodeChild::Node(index) => {
                let (Some(node), Some(already_split)) =
                    (nodes.get(index).copied(), split.get_mut(index))
                else {
                    continue;
                };
                if std::mem::replace(already_split, true) {
                    continue;
                }
                let right = clip_polygon(&polygon, node, true);
                let left = clip_polygon(&polygon, node, false);
                // The right subtree is popped, and so assigned, first.
                pending.push((node.left, left));
                pending.push((node.right, right));
            }
        }
    }
}

fn clip_polygon(
    polygon: &[MapVertex],
    node: redlink_resources::MapNode,
    positive: bool,
) -> Vec<MapVertex> {
    clip_polygon_to_line(
        polygon,
        MapVertex { x: f64::from(node.x), y: f64::from(node.y) },
        f64::from(node.dx),
        f64::from(node.dy),
        positive,
    )
}

fn clip_polygon_to_line(
    polygon: &[MapVertex],
    origin: MapVertex,
    dx: f64,
    dy: f64,
    positive: bool,
) -> Vec<MapVertex> {
    if dx == 0.0 && dy == 0.0 {
        return polygon.to_vec();
    }
    let mut result = Vec::new();
    for (current, next) in
        polygon.iter().zip(polygon.iter().cycle().skip(1)).take(polygon.len())
    {
        let current_side = side(*current, origin, dx, dy);
        let next_side = side(*next, origin, dx, dy);
        let current_inside = inside(current_side, positive);
        let next_inside = inside(next_side, positive);
        // Preserve the input boundary order. The next clipping pass treats
        // adjacent output vertices as an edge, so emitting the intersection
        // before an inside vertex would create a crossed polygon.
        if current_inside {
            result.push(*current);
        }
        if current_inside != next_inside {
            let amount = current_side / (current_side - next_side);
            result.push(MapVertex {
                x: current.x + (next.x - current.x) * amount,
                y: current.y + (next.y - current.y) * amount,
            });
        }
    }
    result
}

fn inside(value: f64, positive: bool) -> bool {
    if positive { value >= 0.0 } else { value <= 0.0 }
}

fn side(point: MapVertex, origin: MapVertex, dx: f64, dy: f64) -> f64 {
    (point.x - origin.x) * dy - (point.y - origin.y) * dx
}

#[cfg(test)]
mod tests {
    use super::*;
    use redlink_resources::MapNode;

    #[test]
    fn clipping_keeps_boundary_order_for_later_partitions() {
        let polygon = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        let first = MapNode {
            x: 0,
            y: 0,
            dx: 0,
            dy: 1,
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        };
        let second = MapNode {
            x: 0,
            y: 0,
            dx: -1,
            dy: 0,
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        };

        let clipped =
            clip_polygon(&clip_polygon(&polygon, first, true), second, true);

        assert_eq!(
            clipped,
            [
                MapVertex { x: 1.0, y: 0.0 },
                MapVertex { x: 1.0, y: 1.0 },
                MapVertex { x: 0.0, y: 1.0 },
                MapVertex { x: 0.0, y: 0.0 },
            ]
        );
        assert!(polygon_area(&clipped) > 0.01);
    }

    #[test]
    fn clipping_through_vertices_repeats_them_until_cleaned() {
        let square = vec![
            MapVertex { x: 0.0, y: 0.0 },
            MapVertex { x: 64.0, y: 0.0 },
            MapVertex { x: 64.0, y: 64.0 },
            MapVertex { x: 0.0, y: 64.0 },
        ];
        // The diagonal passes exactly through two corners.
        let mut clipped = clip_polygon_to_line(
            &square,
            MapVertex { x: 0.0, y: 0.0 },
            64.0,
            64.0,
            true,
        );
        assert_eq!(clipped.len(), 5);

        remove_coincident_vertices(&mut clipped);

        assert_eq!(clipped, [square[0], square[1], square[2]]);
    }

    #[test]
    fn repeated_vertices_do_not_invalidate_a_convex_cell() {
        // With every corner repeated, no three consecutive vertices turn.
        let corners = [
            MapVertex { x: 96.0, y: -32.0 },
            MapVertex { x: 96.0, y: 136.0 },
            MapVertex { x: 0.0, y: 160.0 },
        ];
        let mut polygon: Vec<_> =
            corners.iter().flat_map(|corner| [*corner, *corner]).collect();
        assert!(!polygon_is_strictly_convex(&polygon));

        remove_coincident_vertices(&mut polygon);

        assert_eq!(polygon, corners);
        assert!(polygon_is_strictly_convex(&polygon));
    }

    #[test]
    fn coincident_vertex_removal_wraps_and_keeps_distinct_corners() {
        let mut polygon = vec![
            MapVertex { x: 0.0, y: 0.0 },
            MapVertex { x: 64.0, y: 0.0 },
            MapVertex { x: 64.0, y: 1.0e-9 },
            MapVertex { x: 64.0, y: 64.0 },
            MapVertex { x: 1.0e-9, y: 0.0 },
        ];
        remove_coincident_vertices(&mut polygon);
        assert_eq!(
            polygon,
            [
                MapVertex { x: 0.0, y: 0.0 },
                MapVertex { x: 64.0, y: 0.0 },
                MapVertex { x: 64.0, y: 64.0 },
            ]
        );
    }

    #[test]
    fn cyclic_bsp_nodes_terminate_and_keep_reachable_leaves() {
        let seed = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        // Node 1 is the root; node 0 references both itself and the root.
        let nodes = [
            MapNode {
                x: 0,
                y: 0,
                dx: 1,
                dy: 0,
                right: MapNodeChild::Node(0),
                left: MapNodeChild::Node(1),
            },
            MapNode {
                x: 0,
                y: 0,
                dx: 0,
                dy: 1,
                right: MapNodeChild::Subsector(0),
                left: MapNodeChild::Node(0),
            },
        ];
        let mut polygons = vec![None];

        split_bsp_cells(&nodes, MapNodeChild::Node(1), seed, &mut polygons);

        let right = polygons[0].as_deref().unwrap();
        assert!(right.iter().all(|point| point.x >= 0.0));
        assert_eq!(polygon_area(right), 4.0);
    }

    #[test]
    fn deep_bsp_chains_do_not_exhaust_the_call_stack() {
        // A degenerate tree: every node keeps its right side as a leaf and
        // descends left, deeper than recursion on a test thread could go.
        let depth = 200_000;
        let nodes: Vec<_> = (0..depth)
            .map(|index| MapNode {
                x: 0,
                y: 0,
                dx: 0,
                dy: 1,
                right: MapNodeChild::Subsector(1),
                left: match index {
                    0 => MapNodeChild::Subsector(0),
                    _ => MapNodeChild::Node(index - 1),
                },
            })
            .collect();
        let seed = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        let mut polygons = vec![None, None];

        split_bsp_cells(
            &nodes,
            MapNodeChild::Node(depth - 1),
            seed,
            &mut polygons,
        );

        let innermost = polygons[0].as_deref().unwrap();
        assert!(innermost.iter().all(|point| point.x <= 0.0));
    }

    #[test]
    fn bsp_split_produces_disjoint_child_cells() {
        let seed = vec![
            MapVertex { x: -1.0, y: -1.0 },
            MapVertex { x: 1.0, y: -1.0 },
            MapVertex { x: 1.0, y: 1.0 },
            MapVertex { x: -1.0, y: 1.0 },
        ];
        let nodes = [MapNode {
            x: 0,
            y: 0,
            dx: 0,
            dy: 1,
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        }];
        let mut polygons = vec![None, None];

        split_bsp_cells(&nodes, MapNodeChild::Node(0), seed, &mut polygons);

        let right = polygons[0].as_deref().unwrap();
        let left = polygons[1].as_deref().unwrap();
        assert!(right.iter().all(|point| point.x >= 0.0));
        assert!(left.iter().all(|point| point.x <= 0.0));
        assert_eq!(polygon_area(right) + polygon_area(left), 8.0);
    }

    #[test]
    fn a_pillar_corner_in_a_leaf_keeps_the_plane_on_both_sides() {
        let point = |x, y| MapVertex { x, y };
        let cell = [
            point(0.0, 0.0),
            point(0.0, 64.0),
            point(64.0, 64.0),
            point(64.0, 0.0),
        ];
        // Two faces of a pillar filling the cell's north-west quarter: east
        // along x = 32, then north along y = 32, so the corner turns left.
        let boundaries = [
            (point(32.0, 32.0), point(32.0, 64.0)),
            (point(0.0, 32.0), point(32.0, 32.0)),
        ];
        let segs = [
            MapSeg { start: 1, end: 2, linedef: None, direction: 0 },
            MapSeg { start: 0, end: 1, linedef: None, direction: 0 },
        ];

        let groups = reflex_groups(&segs, &boundaries);
        assert_eq!(groups.len(), 1);
        let pieces: Vec<_> = groups
            .iter()
            .flat_map(|group| {
                let lines = cut_lines(
                    group,
                    &segs,
                    &boundaries,
                    &boundaries,
                    &Walls::new(),
                );
                front_of_any(&cell, &lines)
            })
            .filter(|piece| polygon_area(piece) > 0.0)
            .collect();

        // Everything but the pillar's quarter, without overlap.
        let area: f64 = pieces.iter().map(|piece| polygon_area(piece)).sum();
        assert_eq!(area, polygon_area(&cell) * 0.75);
        assert!(pieces.iter().all(|piece| polygon_is_strictly_convex(piece)));
    }

    #[test]
    fn a_right_turn_keeps_each_seg_bounding_the_leaf() {
        let point = |x, y| MapVertex { x, y };
        let boundaries = [
            (point(0.0, 32.0), point(32.0, 32.0)),
            (point(32.0, 32.0), point(32.0, 0.0)),
        ];
        let segs = [
            MapSeg { start: 0, end: 1, linedef: None, direction: 0 },
            MapSeg { start: 1, end: 2, linedef: None, direction: 0 },
        ];

        assert_eq!(reflex_groups(&segs, &boundaries).len(), 2);
    }

    /// Area kept of a 64-unit cell by a SEG from (64, 0) to (48, 1), a stub
    /// tilted off the cell's bottom edge, and a line 7 meeting `walls`.
    fn kept_beside_a_tilted_stub(walls: &Walls) -> f64 {
        let point = |x, y| MapVertex { x, y };
        let cell = [
            point(0.0, 0.0),
            point(0.0, 64.0),
            point(64.0, 64.0),
            point(64.0, 0.0),
        ];
        let stub = (point(64.0, 0.0), point(48.0, 1.0));
        let segs = [MapSeg { start: 0, end: 1, linedef: None, direction: 0 }];
        let lines = cut_lines(&[0], &segs, &[stub], &[stub], walls);
        let pieces = front_of_any(&cell, &lines);
        pieces.iter().map(|piece| polygon_area(piece)).sum::<f64>() / 2.0
    }

    #[test]
    fn a_seg_cuts_only_behind_itself_where_its_wall_ends() {
        // Only the triangle behind the stub goes, not the wedge its line
        // would cut along the whole cell.
        assert_eq!(kept_beside_a_tilted_stub(&Walls::new()), 4096.0 - 8.03125);
        // A wall going straight on from the stub's end bounds the rest.
        let walls = Walls::from([(1, vec![(7, -48.0, 3.0)])]);
        assert_eq!(kept_beside_a_tilted_stub(&walls), 4096.0 - 128.0);
    }

    #[test]
    fn a_plane_reaches_seg_ends_just_outside_its_cell() {
        let point = |x, y| MapVertex { x, y };
        let mut piece = vec![
            point(0.0, 0.0),
            point(0.0, 64.0),
            point(64.0, 64.0),
            point(64.0, 0.0),
        ];
        let ends = [(point(32.0, -1.0), point(32.0, -5.0))];
        reach_seg_ends(&mut piece, &ends);
        // The end 1 unit out is reached; the one 5 units out is not.
        assert_eq!(polygon_area(&piece) / 2.0, 4096.0 + 32.0);
        assert!(polygon_is_strictly_convex(&piece));
        assert!(signed_area(&piece) < 0.0, "keeps the piece's winding");
    }

    #[test]
    fn a_plane_splits_where_its_segs_stop_facing_it() {
        let point = |x, y| MapVertex { x, y };
        let cell = [
            point(0.0, 0.0),
            point(0.0, 64.0),
            point(64.0, 64.0),
            point(64.0, 0.0),
        ];
        // A wall along the cell's south edge, facing north, for x 0 to 16.
        let wall = (point(16.0, 0.0), point(0.0, 0.0));
        let strip = facing_strip((&wall, &wall)).unwrap();
        let (faced, unfaced) = split_by_strips(&cell, &[strip]);
        let area = |parts: &[Vec<MapVertex>]| {
            parts.iter().map(|part| polygon_area(part)).sum::<f64>() / 2.0
        };
        assert_eq!(area(&faced), 16.0 * 64.0);
        assert_eq!(area(&unfaced), 48.0 * 64.0);
    }

    #[test]
    fn cutting_a_leaf_many_times_leaves_no_empty_pieces() {
        let point = |x, y| MapVertex { x, y };
        let cell = vec![
            point(0.0, 0.0),
            point(0.0, 64.0),
            point(64.0, 64.0),
            point(64.0, 0.0),
        ];
        // The whole cell lies in front of the first line, none of it behind.
        let wall = (point(-8.0, 0.0), point(-8.0, 64.0));
        let mut pieces = vec![cell.clone()];
        for _ in 0..20 {
            pieces = parts_in_front(&pieces, &[wall, wall]);
            assert_eq!(pieces, std::slice::from_ref(&cell));
        }
    }

    #[test]
    fn the_first_seg_facing_a_point_gives_its_sector() {
        let point = |x, y| MapVertex { x, y };
        let line = |a, b| (a, b);
        let near = line(point(64.0, 0.0), point(0.0, 0.0));
        let far = line(point(64.0, -8.0), point(0.0, -8.0));
        let short = line(point(8.0, 2.0), point(0.0, 2.0));
        let segs = FacingSegs::new(vec![
            (1, far, far),
            (2, near, near),
            (3, short, short),
        ]);
        assert_eq!(segs.nearest_sector(point(32.0, 4.0)), Some(2));
        assert_eq!(segs.nearest_sector(point(4.0, 4.0)), Some(3));
        assert_eq!(segs.nearest_sector(point(32.0, -16.0)), None);
        let wall = line(point(48.0, 3.0), point(16.0, 3.0));
        let walled = FacingSegs::new(vec![(2, near, near), (4, wall, wall)]);
        assert_eq!(walled.nearest_sector(point(32.0, 4.0)), Some(4));
        let away = line(point(16.0, 3.0), point(48.0, 3.0));
        let behind = FacingSegs::new(vec![(2, near, near), (4, away, away)]);
        assert_eq!(behind.nearest_sector(point(32.0, 4.0)), Some(2));
        // A SEG many cells away still counts.
        let remote = line(point(9000.0, -5000.0), point(0.0, -5000.0));
        let remote = FacingSegs::new(vec![(5, remote, remote)]);
        assert_eq!(remote.nearest_sector(point(32.0, 4.0)), Some(5));
    }
}

#[cfg(test)]
#[path = "tests/carriers.rs"]
mod carrier_tests;
