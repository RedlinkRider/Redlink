//! The planes of each BSP leaf, as convex pieces.

use std::collections::HashMap;

use redlink_resources::{
    DecodedMap, MapLinedef, MapNodeChild, MapSeg, MapSidedef, MapSubsector,
    MapVertex, resolve_base_subsector_sector,
};

use super::partitions::{repair_bsp_partitions, split_bsp_cells};
use super::polygon::{
    Boundary, centroid, clip_polygon_to_line, convex_hull, front_of_any,
    has_area, parts_behind, parts_in_front, polygon_area,
    polygon_is_strictly_convex, remove_coincident_vertices, side, signed_area,
    split_by_line,
};
use super::sector_lines::SectorLines;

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
/// drawn with the sector around them.
///
/// The original marks a leaf's planes only in the columns of its own walls;
/// elsewhere the plane of the wall behind shows, as where a node builder
/// leaves a sliver of one sector across another's floor, or files a SEG in a
/// leaf it cuts short.
#[derive(Clone, Debug, Default)]
pub(crate) struct LeafPlanes {
    pub(crate) own: Vec<Vec<MapVertex>>,
    pub(crate) handed: Vec<(usize, Vec<MapVertex>)>,
}

impl LeafPlanes {
    fn outside_void(self, sector_lines: &SectorLines) -> Self {
        let own = self
            .own
            .into_iter()
            .flat_map(|piece| outside_void(piece, sector_lines))
            .collect();
        let handed = self
            .handed
            .into_iter()
            .flat_map(|(sector, piece)| {
                outside_void(piece, sector_lines)
                    .into_iter()
                    .map(move |part| (sector, part))
            })
            .collect();
        Self { own, handed }
    }
}

/// Reconstructs bounded leaves from BSP partitions and explicit seg boundaries,
/// as convex pieces; a rejected leaf has none.
pub(crate) fn bsp_cell_polygons(
    map: &DecodedMap,
    sidedefs: &[MapSidedef],
    vertices: &[MapVertex],
    sector_lines: &SectorLines,
) -> Vec<LeafPlanes> {
    let segs: Vec<_> = map.segs().collect();
    let subsectors: Vec<_> = map.subsectors().collect();
    let mut planes = vec![LeafPlanes::default(); subsectors.len()];
    let Some(seed) = SeedCell::around(vertices) else {
        return planes;
    };
    let lines: Vec<_> = map.linedefs().collect();
    let mut nodes: Vec<_> = map.nodes().collect();
    repair_bsp_partitions(&mut nodes, &segs, &lines, vertices);
    let mut cells = vec![None; subsectors.len()];
    let root = nodes
        .len()
        .checked_sub(1)
        .map_or(MapNodeChild::Subsector(0), MapNodeChild::Node);
    let shared = split_bsp_cells(&nodes, root, seed.polygon(), &mut cells);
    let builder = LeafBuilder {
        lines: &lines,
        vertices,
        walls: one_sided_walls(&lines, vertices),
        seed,
        sector_lines,
    };

    for ((subsector, planes), cell) in
        subsectors.iter().zip(&mut planes).zip(cells)
    {
        let Some((segs, cell)) = leaf_segs(subsector, &segs).zip(cell) else {
            continue;
        };
        let sector = resolve_base_subsector_sector(segs, &lines, sidedefs)
            .map(|(sector, _)| sector);
        if let Some(built) = builder.planes(segs, sector, cell) {
            *planes = built;
        }
    }
    for group in shared {
        let sector = |index: usize| {
            let run = leaf_segs(subsectors.get(index)?, &segs)?;
            resolve_base_subsector_sector(run, &lines, sidedefs)
                .map(|(id, _)| id)
        };
        remove_duplicate_planes(&mut planes, &group, sector);
    }
    planes
}

/// The SEGs of a leaf, or `None` when its range is invalid.
pub(super) fn leaf_segs<'a>(
    subsector: &MapSubsector,
    segs: &'a [MapSeg],
) -> Option<&'a [MapSeg]> {
    let end = subsector.first_seg.checked_add(subsector.seg_count)?;
    segs.get(subsector.first_seg..end)
}

/// A zero-length partition gives both children the same cell. A piece
/// clipped away behind one leaf's walls can already belong to another leaf.
/// Keep the original plane where it covers the entire replacement.
fn remove_duplicate_planes(
    planes: &mut [LeafPlanes],
    group: &[usize],
    sector: impl Fn(usize) -> Option<usize>,
) {
    let mut by_sector = HashMap::<usize, Vec<usize>>::new();
    for &index in group {
        if let Some(id) = sector(index) {
            by_sector.entry(id).or_default().push(index);
        }
    }
    for &index in group {
        let Some(leaf) = planes.get_mut(index) else { continue };
        let mut handed = std::mem::take(&mut leaf.handed);
        handed.retain(|(around, piece)| {
            !by_sector.get(around).into_iter().flatten().any(|&other| {
                other != index
                    && planes.get(other).is_some_and(|leaf| {
                        leaf.own.iter().any(|own| covers(own, piece))
                    })
            })
        });
        if let Some(leaf) = planes.get_mut(index) {
            leaf.handed = handed;
        }
    }
}

/// Both polygons are convex. All corners must lie inside every edge.
fn covers(outer: &[MapVertex], inner: &[MapVertex]) -> bool {
    let winding = signed_area(outer).signum();
    outer.iter().zip(outer.iter().cycle().skip(1)).all(|(a, b)| {
        inner.iter().all(|point| {
            side(*point, *a, b.x - a.x, b.y - a.y) * winding <= 0.0
        })
    })
}

/// The rectangle the partitions cut into cells: the map's bounds and a wide
/// margin. A piece that still touches its edge is open to the outside.
struct SeedCell {
    min: MapVertex,
    max: MapVertex,
}

impl SeedCell {
    fn around(vertices: &[MapVertex]) -> Option<Self> {
        let (min_x, max_x, min_y, max_y) = vertices.iter().fold(
            (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ),
            |(min_x, max_x, min_y, max_y), vertex| {
                (
                    min_x.min(vertex.x),
                    max_x.max(vertex.x),
                    min_y.min(vertex.y),
                    max_y.max(vertex.y),
                )
            },
        );
        if !min_x.is_finite() {
            return None;
        }
        let margin = (max_x - min_x).max(max_y - min_y).max(1.0);
        Some(Self {
            min: MapVertex { x: min_x - margin, y: min_y - margin },
            max: MapVertex { x: max_x + margin, y: max_y + margin },
        })
    }

    fn polygon(&self) -> Vec<MapVertex> {
        let Self { min, max } = self;
        vec![
            MapVertex { x: min.x, y: min.y },
            MapVertex { x: max.x, y: min.y },
            MapVertex { x: max.x, y: max.y },
            MapVertex { x: min.x, y: max.y },
        ]
    }

    fn edge_touches(&self, piece: &[MapVertex]) -> bool {
        piece.iter().any(|point| {
            point.x == self.min.x
                || point.x == self.max.x
                || point.y == self.min.y
                || point.y == self.max.y
        })
    }
}

/// What every leaf of a map is built from.
struct LeafBuilder<'a> {
    lines: &'a [MapLinedef],
    vertices: &'a [MapVertex],
    walls: Walls,
    seed: SeedCell,
    sector_lines: &'a SectorLines,
}

impl LeafBuilder<'_> {
    /// Planes of the leaf that `segs` bound within `cell`, or `None` when a
    /// SEG names a missing vertex. `sector` is the leaf's own.
    fn planes(
        &self,
        segs: &[MapSeg],
        sector: Option<usize>,
        cell: Vec<MapVertex>,
    ) -> Option<LeafPlanes> {
        let boundaries = self.boundaries(segs)?;
        let ends = self.seg_ends(segs)?;
        let (pieces, cut_away) = self.cut_cell(cell, segs, &boundaries, &ends);
        let (open, mut pieces): (Vec<_>, Vec<_>) = pieces
            .into_iter()
            .filter(|piece| has_area(piece))
            .partition(|piece| self.seed.edge_touches(piece));

        let mut planes = LeafPlanes::default();
        planes.handed.extend(
            cut_away.into_iter().flat_map(|part| self.split_by_sector(part)),
        );
        // The nodes can leave a leaf open past the map's edge. The lines
        // around its sector still bound it.
        for (around, part) in
            open.into_iter().flat_map(|piece| self.split_by_sector(piece))
        {
            if sector == Some(around) {
                pieces.push(part);
            } else {
                planes.handed.push((around, part));
            }
        }
        let strips: Vec<_> =
            boundaries.iter().zip(&ends).filter_map(facing_strip).collect();
        for piece in pieces {
            let mut part = self.hand_over(piece, &strips, sector);
            for piece in &mut part.own {
                reach_seg_ends(piece, &ends);
            }
            planes.own.extend(part.own);
            planes.handed.extend(part.handed);
        }
        Some(planes.outside_void(self.sector_lines))
    }

    /// The line each SEG lies on, facing as the SEG does.
    fn boundaries(&self, segs: &[MapSeg]) -> Option<Vec<Boundary>> {
        segs.iter()
            .map(|seg| {
                let (start, end) = seg
                    .linedef
                    .and_then(|line_index| self.lines.get(line_index))
                    .and_then(|line| match seg.direction {
                        0 => Some((line.start, line.end)),
                        1 => Some((line.end, line.start)),
                        _ => None,
                    })
                    .unwrap_or((seg.start, seg.end));
                self.points(start, end)
            })
            .collect()
    }

    fn seg_ends(&self, segs: &[MapSeg]) -> Option<Vec<Boundary>> {
        segs.iter().map(|seg| self.points(seg.start, seg.end)).collect()
    }

    fn points(&self, start: usize, end: usize) -> Option<Boundary> {
        Some((*self.vertices.get(start)?, *self.vertices.get(end)?))
    }

    /// The sector around a part that isn't drawn with its leaf's own.
    fn surrounding(&self, part: &[MapVertex]) -> Option<usize> {
        self.sector_lines.surrounding(centroid(part))
    }

    /// Splits a part along the sector lines through it into pieces with the
    /// sector around each, without those in the void or open to the outside.
    /// A partition a node builder rounded can leave a strip of the next room
    /// behind a wall.
    fn split_by_sector(
        &self,
        part: Vec<MapVertex>,
    ) -> Vec<(usize, Vec<MapVertex>)> {
        let mut pieces = vec![part.clone()];
        for line in self.sector_lines.in_box_around(&part) {
            pieces = pieces
                .iter()
                .flat_map(|piece| split_by_line(piece, line.start, line.end))
                .collect();
        }
        pieces
            .into_iter()
            .filter(|piece| {
                polygon_is_strictly_convex(piece)
                    && !self.seed.edge_touches(piece)
            })
            .filter_map(|piece| Some((self.surrounding(&piece)?, piece)))
            .collect()
    }

    /// Cuts the cell along the leaf's SEGs: the parts in front of them, and
    /// those behind.
    fn cut_cell(
        &self,
        cell: Vec<MapVertex>,
        segs: &[MapSeg],
        boundaries: &[Boundary],
        ends: &[Boundary],
    ) -> (Vec<Vec<MapVertex>>, Vec<Vec<MapVertex>>) {
        let mut pieces = vec![cell];
        let mut cut_away = Vec::new();
        for group in reflex_groups(segs, boundaries) {
            let lines = cut_lines(&group, segs, boundaries, ends, &self.walls);
            let mut behind = parts_behind(&pieces, &lines);
            behind.extend(parts_behind(&cut_away, &lines));
            behind.extend(parts_in_front(&cut_away, &lines));
            cut_away = behind;
            pieces = parts_in_front(&pieces, &lines);
        }
        (pieces, cut_away)
    }

    /// Splits a piece into the parts that stay with the leaf and those that
    /// none of its SEGs face and another sector surrounds.
    fn hand_over(
        &self,
        piece: Vec<MapVertex>,
        strips: &[[Boundary; 3]],
        sector: Option<usize>,
    ) -> LeafPlanes {
        let (mut own, unfaced) = split_by_strips(&piece, strips);
        let mut handed = Vec::new();
        for part in unfaced {
            match self.surrounding(&part) {
                Some(other) if sector != Some(other) => {
                    handed.push((other, part));
                }
                None => {
                    let split = self.split_by_sector(part.clone());
                    if split.iter().all(|(around, _)| sector == Some(*around)) {
                        own.push(part);
                    } else {
                        for (around, piece) in split {
                            if sector == Some(around) {
                                own.push(piece);
                            } else {
                                handed.push((around, piece));
                            }
                        }
                    }
                }
                _ => own.push(part),
            }
        }
        if handed.is_empty() {
            own = vec![piece];
        }
        LeafPlanes { own, handed }
    }
}

/// Widest part behind a wall that stays, in units. It can't be seen past the
/// wall and covers the seam at its foot, where rounding leaves pinholes.
const MAX_SLIVER_WIDTH: f64 = 2.0;

fn is_sliver(part: &[MapVertex]) -> bool {
    let around: f64 = part
        .iter()
        .zip(part.iter().cycle().skip(1))
        .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
        .sum();
    polygon_area(part) < MAX_SLIVER_WIDTH * around
}

/// The parts of a convex piece inside the map: the piece whole, unless the
/// walls that run through it leave some part of it in the void.
pub(super) fn outside_void(
    piece: Vec<MapVertex>,
    sector_lines: &SectorLines,
) -> Vec<Vec<MapVertex>> {
    let mut parts = vec![piece.clone()];
    for wall in
        sector_lines.in_box_around(&piece).filter(|line| line.bounds_void())
    {
        parts = parts
            .iter()
            .flat_map(|part| split_by_line(part, wall.start, wall.end))
            .collect();
    }
    let count = parts.len();
    parts.retain(|part| {
        is_sliver(part) || !sector_lines.is_void(centroid(part))
    });
    if parts.len() == count { vec![piece] } else { parts }
}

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
