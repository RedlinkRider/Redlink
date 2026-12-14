//! Finds the sector around linedefs that stand free inside it.
//!
//! Maps hang fake force fields and lifts on lines that touch no wall and name
//! only dummy sectors. From where a dummy plane can't be seen, the original
//! shows the plane of the walls behind it.

use std::collections::{BTreeSet, HashMap};

use redlink_resources::{MapLinedef, MapSector, MapSidedef, MapVertex};

use super::super::polygon::{centroid, split_by_line};
use super::super::sector_lines::{SectorLine, SectorLines};

/// Rays that show a group to be ordinary when all meet a sector it names.
const PROBES: u32 = 3;

pub(super) struct FreeStandingLines<'a> {
    sector_lines: &'a SectorLines,
    /// Sectors named by each group of lines joined at their vertices, if it
    /// has no one-sided line and stands in a sector it doesn't name.
    groups: Vec<Option<BTreeSet<usize>>>,
    group_of_line: Vec<usize>,
}

/// A sector and which of its planes a part of a leaf draws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ShownPlanes {
    pub(super) sector: usize,
    pub(super) floor: bool,
    pub(super) ceiling: bool,
    /// The sector past whose untextured step the planes go on.
    pub(super) step: Option<usize>,
}

impl ShownPlanes {
    /// Both planes of `sector`.
    pub(super) const fn whole(sector: usize) -> Self {
        Self { sector, floor: true, ceiling: true, step: None }
    }
}

/// A convex part of a leaf and what shows past its own planes there.
pub(super) type SurroundedPart = (Vec<MapVertex>, Option<ShownPlanes>);

impl<'a> FreeStandingLines<'a> {
    pub(super) fn new(
        lines: &[MapLinedef],
        sides: &[MapSidedef],
        vertices: &[MapVertex],
        sector_lines: &'a SectorLines,
    ) -> Self {
        let sector = |side: Option<usize>| {
            side.and_then(|index| sides.get(index)).map(|side| side.sector)
        };
        let group_of_line = joined_lines(lines, vertices);
        let mut groups: Vec<_> =
            lines.iter().map(|_| Some(BTreeSet::new())).collect();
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
        }
        let mut lines =
            Self { sector_lines, groups: Vec::new(), group_of_line };
        for (named, point) in groups.iter_mut().zip(lines.outermost_points()) {
            let stands_apart = named.as_ref().zip(point).is_some_and(
                |(named, (group, point))| {
                    let ordinary = (0..PROBES).all(|ray| {
                        let facing = lines.sector_lines.first_met(
                            point,
                            ray,
                            lines.outside(group),
                        );
                        !facing.is_disjoint(named)
                    });
                    !ordinary
                        && sector_lines
                            .surrounding_past(point, lines.outside(group))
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
        for line in self.sector_lines.iter() {
            let Some(&group) = self.group_of_line.get(line.linedef) else {
                continue;
            };
            let Some(entry) = points.get_mut(group) else { continue };
            for point in [line.start, line.end] {
                if entry.is_none_or(|(_, other): (usize, MapVertex)| {
                    (point.x, point.y) < (other.x, other.y)
                }) {
                    *entry = Some((group, point));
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
                step: None,
            })
        };
        let mut parts = Vec::new();
        for piece in pieces {
            let mut split = vec![piece.clone()];
            let near = self.sector_lines.in_box_around(piece);
            for line in near.filter(|line| self.outside(group)(line)) {
                split = split
                    .iter()
                    .flat_map(|part| split_by_line(part, line.start, line.end))
                    .collect();
            }
            parts.extend(split);
        }
        let parts: Vec<_> = parts
            .into_iter()
            .map(|part| {
                let around = self
                    .sector_lines
                    .surrounding_past(centroid(&part), self.outside(group))
                    .filter(|around| !named.contains(around))
                    .and_then(shows);
                (part, around)
            })
            .collect();
        parts.iter().any(|(_, around)| around.is_some()).then_some(parts)
    }

    /// Whether a line is not in `group`.
    fn outside(&self, group: usize) -> impl Fn(&SectorLine) -> bool {
        move |line| self.group_of_line.get(line.linedef) != Some(&group)
    }
}

/// Group of each line: lines that share a vertex position are in one group.
pub(in super::super) fn joined_lines(
    lines: &[MapLinedef],
    vertices: &[MapVertex],
) -> Vec<usize> {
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
