//! Finds the sector around linedefs that stand free inside it.
//!
//! Maps hang fake force fields and lifts on lines that touch no wall and name
//! only dummy sectors. From where a dummy plane can't be seen, the original
//! shows the plane of the walls behind it.

use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;

use redlink_resources::{MapLinedef, MapSector, MapSidedef, MapVertex};

use super::super::geometry::split_by_line;
use super::super::line_grid::LineGrid;

/// Rays cast from a point to find the sector around it.
const RAYS: u32 = 16;

/// Rays that show a group to be ordinary when all meet a sector it names.
const PROBES: u32 = 3;

/// Turns the rays off the axes, where they would pass through vertices.
const RAY_OFFSET: f64 = 0.1234;

/// Largest distance between crossings of coincident lines.
const COINCIDENT: f64 = 1.0e-3;

pub(super) struct FreeStandingLines {
    edges: Vec<Edge>,
    grid: LineGrid,
    /// Sectors named by each group of lines joined at their vertices, if it
    /// has no one-sided line and stands in a sector it doesn't name.
    groups: Vec<Option<BTreeSet<usize>>>,
    group_of_line: Vec<usize>,
}

/// A line between two sectors, or one sector and the void.
struct Edge {
    start: MapVertex,
    end: MapVertex,
    front: Option<usize>,
    back: Option<usize>,
    group: usize,
}

/// A sector and which of its planes a part of a leaf draws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ShownPlanes {
    pub(super) sector: usize,
    pub(super) floor: bool,
    pub(super) ceiling: bool,
}

/// A convex part of a leaf and what shows past its own planes there.
pub(super) type SurroundedPart = (Vec<MapVertex>, Option<ShownPlanes>);

impl FreeStandingLines {
    pub(super) fn new(
        lines: &[MapLinedef],
        sides: &[MapSidedef],
        vertices: &[MapVertex],
    ) -> Self {
        let sector = |side: Option<usize>| {
            side.and_then(|index| sides.get(index)).map(|side| side.sector)
        };
        let group_of_line = joined_lines(lines, vertices);
        let mut groups: Vec<_> =
            lines.iter().map(|_| Some(BTreeSet::new())).collect();
        let mut edges = Vec::new();
        for (line, &group) in lines.iter().zip(&group_of_line) {
            let front = sector(line.front);
            let back = sector(line.back);
            if let Some(entry) = groups.get_mut(group) {
                if front.is_none() || back.is_none() {
                    *entry = None;
                } else if let Some(named) = entry {
                    named.extend([front, back].into_iter().flatten());
                }
            }
            if let (Some(&start), Some(&end)) =
                (vertices.get(line.start), vertices.get(line.end))
                && front != back
            {
                edges.push(Edge { start, end, front, back, group });
            }
        }
        let grid =
            LineGrid::new(edges.iter().map(|edge| (edge.start, edge.end)));
        let mut lines = Self { edges, grid, groups: Vec::new(), group_of_line };
        for (named, point) in groups.iter_mut().zip(lines.outermost_points()) {
            let stands_apart = named.as_ref().zip(point).is_some_and(
                |(named, (group, point))| {
                    let ordinary = (0..PROBES).all(|ray| {
                        let facing = lines.first_met(point, group, ray);
                        !facing.is_disjoint(named)
                    });
                    !ordinary
                        && lines
                            .surrounding(point, group)
                            .is_some_and(|around| !named.contains(&around))
                },
            );
            if !stands_apart {
                *named = None;
            }
        }
        lines.groups = groups;
        lines
    }

    /// Each group's leftmost vertex, which none of its loops surrounds.
    fn outermost_points(&self) -> Vec<Option<(usize, MapVertex)>> {
        let mut points = vec![None; self.group_of_line.len()];
        for edge in &self.edges {
            let Some(entry) = points.get_mut(edge.group) else { continue };
            for point in [edge.start, edge.end] {
                if entry.is_none_or(|(_, other): (usize, MapVertex)| {
                    (point.x, point.y) < (other.x, other.y)
                }) {
                    *entry = Some((edge.group, point));
                }
            }
        }
        points
    }

    /// Splits a leaf's `pieces`, drawn with the sector `own` that `line`
    /// names, where the sector around the line's group changes. `None` when
    /// no other sector's planes can show there.
    pub(super) fn surrounded_parts(
        &self,
        line: usize,
        own: usize,
        pieces: &[Vec<MapVertex>],
        sectors: &[MapSector],
        moving: &BTreeSet<usize>,
    ) -> Option<Vec<SurroundedPart>> {
        let group = *self.group_of_line.get(line)?;
        let named = &self.groups.get(group)?.as_ref()?;
        // A surrounding plane shows past the leaf's own or, at the same
        // height, once either moves. It must not cover a pit.
        let shows = |sector: usize| {
            let (inner, outer) = (sectors.get(own)?, sectors.get(sector)?);
            let moves = moving.contains(&own) || moving.contains(&sector);
            let past = |distance: i32| distance > 0 || distance == 0 && moves;
            let floor = past(inner.floor_height - outer.floor_height);
            let ceiling = past(outer.ceiling_height - inner.ceiling_height);
            (sector != own && (floor || ceiling)).then_some(ShownPlanes {
                sector,
                floor,
                ceiling,
            })
        };
        let mut parts = Vec::new();
        for piece in pieces {
            let mut split = vec![piece.clone()];
            let near = self.grid.in_box_around(piece.iter().copied());
            for edge in self.others(near, group) {
                split = split
                    .iter()
                    .flat_map(|part| split_by_line(part, edge.start, edge.end))
                    .collect();
            }
            parts.extend(split);
        }
        let parts: Vec<_> = parts
            .into_iter()
            .map(|part| {
                let around = self
                    .surrounding(centroid(&part), group)
                    .filter(|around| !named.contains(around))
                    .and_then(shows);
                (part, around)
            })
            .collect();
        parts.iter().any(|(_, around)| around.is_some()).then_some(parts)
    }

    /// The sector most rays from `point` meet first, past the lines of
    /// `group`.
    fn surrounding(&self, point: MapVertex, group: usize) -> Option<usize> {
        let mut votes = HashMap::<usize, u32>::new();
        for ray in 0..RAYS {
            for sector in self.first_met(point, group, ray) {
                *votes.entry(sector).or_default() += 1;
            }
        }
        votes
            .into_iter()
            .filter(|(_, count)| count * 2 > RAYS)
            .max_by_key(|&(sector, count)| (count, sector))
            .map(|(sector, _)| sector)
    }

    /// Sectors facing `point` on the nearest lines a ray meets; coincident
    /// lines can name several.
    fn first_met(
        &self,
        point: MapVertex,
        group: usize,
        ray: u32,
    ) -> BTreeSet<usize> {
        let angle = RAY_OFFSET + TAU * f64::from(ray) / f64::from(RAYS);
        let (sin, cos) = angle.sin_cos();
        for reach in self.grid.reaches(point) {
            let end = MapVertex {
                x: point.x + cos * reach,
                y: point.y + sin * reach,
            };
            let near = self.grid.along(point, end);
            let (distance, facing) =
                first_crossed(point, (sin, cos), self.others(near, group));
            if distance + COINCIDENT <= reach {
                return facing;
            }
        }
        BTreeSet::new()
    }

    /// The edges at `indices` that are not in `group`.
    fn others(
        &self,
        indices: Vec<usize>,
        group: usize,
    ) -> impl Iterator<Item = &Edge> {
        indices
            .into_iter()
            .filter_map(|index| self.edges.get(index))
            .filter(move |edge| edge.group != group)
    }
}

/// Distance along a ray to the first of `edges` it meets, and the sectors that
/// face `point` there.
fn first_crossed<'a>(
    point: MapVertex,
    direction: (f64, f64),
    edges: impl Iterator<Item = &'a Edge>,
) -> (f64, BTreeSet<usize>) {
    let mut nearest = f64::INFINITY;
    let mut facing = BTreeSet::new();
    for edge in edges {
        let Some((distance, sector)) = crossing(point, direction, edge) else {
            continue;
        };
        if distance < nearest - COINCIDENT {
            nearest = distance;
            facing.clear();
        }
        if distance <= nearest + COINCIDENT {
            facing.extend(sector);
        }
    }
    (nearest, facing)
}

/// Distance along a ray to an edge and the sector on the side it meets.
fn crossing(
    point: MapVertex,
    (sin, cos): (f64, f64),
    edge: &Edge,
) -> Option<(f64, Option<usize>)> {
    // Distances of both ends from the ray's line.
    let off = |at: MapVertex| (at.x - point.x) * sin - (at.y - point.y) * cos;
    let (start, end) = (off(edge.start), off(edge.end));
    if (start < 0.0) == (end < 0.0) {
        return None;
    }
    let along = |at: MapVertex| (at.x - point.x) * cos + (at.y - point.y) * sin;
    let (from, to) = (along(edge.start), along(edge.end));
    let distance = from + (to - from) * start / (start - end);
    (distance > 0.0)
        .then_some((distance, if start < end { edge.front } else { edge.back }))
}

fn centroid(polygon: &[MapVertex]) -> MapVertex {
    let count = polygon.len().max(1) as f64;
    MapVertex {
        x: polygon.iter().map(|point| point.x).sum::<f64>() / count,
        y: polygon.iter().map(|point| point.y).sum::<f64>() / count,
    }
}

/// Group of each line: lines that share a vertex position are in one group.
fn joined_lines(lines: &[MapLinedef], vertices: &[MapVertex]) -> Vec<usize> {
    fn root(parents: &mut [usize], mut line: usize) -> usize {
        while let Some(parent) = parents.get(line).copied()
            && parent != line
        {
            let above = parents.get(parent).copied().unwrap_or(parent);
            if let Some(entry) = parents.get_mut(line) {
                *entry = above;
            }
            line = above;
        }
        line
    }
    let mut parents: Vec<usize> = (0..lines.len()).collect();
    let mut at_vertex = HashMap::new();
    for (index, line) in lines.iter().enumerate() {
        for vertex in [line.start, line.end] {
            let Some(vertex) = vertices.get(vertex) else { continue };
            let key = (vertex.x.to_bits(), vertex.y.to_bits());
            let other = *at_vertex.entry(key).or_insert(index);
            let (other, own) =
                (root(&mut parents, other), root(&mut parents, index));
            if let Some(parent) = parents.get_mut(own) {
                *parent = other;
            }
        }
    }
    (0..lines.len()).map(|line| root(&mut parents, line)).collect()
}

#[cfg(test)]
mod tests;
