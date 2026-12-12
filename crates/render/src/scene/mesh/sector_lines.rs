//! Finds the sector around a point from the linedefs, whatever the BSP says.

use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;

use redlink_resources::{MapLinedef, MapSidedef, MapVertex};

use super::line_grid::LineGrid;

/// Rays cast from a point to find the sector around it.
const RAYS: u32 = 16;

/// Rays that must see no sector for a point to lie in the void; one may slip
/// through the corner of a wall.
const VOID_RAYS: u32 = 15;

/// Turns the rays off the axes, where they would pass through vertices.
const RAY_OFFSET: f64 = 0.1234;

/// Largest distance between crossings of coincident lines.
const COINCIDENT: f64 = 1.0e-3;

/// The linedefs that bound sectors: all but the self-referencing ones.
pub(super) struct SectorLines {
    lines: Vec<SectorLine>,
    grid: LineGrid,
}

/// A line between two sectors, or one sector and the void.
pub(super) struct SectorLine {
    pub(super) linedef: usize,
    pub(super) start: MapVertex,
    pub(super) end: MapVertex,
    front: Option<usize>,
    back: Option<usize>,
}

impl SectorLine {
    /// Whether the void lies on one side.
    pub(super) const fn bounds_void(&self) -> bool {
        self.front.is_none() || self.back.is_none()
    }
}

impl SectorLines {
    pub(super) fn new(
        lines: &[MapLinedef],
        sides: &[MapSidedef],
        vertices: &[MapVertex],
    ) -> Self {
        let sector = |side: Option<usize>| {
            side.and_then(|index| sides.get(index)).map(|side| side.sector)
        };
        let lines: Vec<_> = lines
            .iter()
            .enumerate()
            .filter_map(|(linedef, line)| {
                let (front, back) = (sector(line.front), sector(line.back));
                let start = *vertices.get(line.start)?;
                let end = *vertices.get(line.end)?;
                (front != back).then_some(SectorLine {
                    linedef,
                    start,
                    end,
                    front,
                    back,
                })
            })
            .collect();
        let grid =
            LineGrid::new(lines.iter().map(|line| (line.start, line.end)));
        Self { lines, grid }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &SectorLine> {
        self.lines.iter()
    }

    /// Lines that may touch the box around `points`.
    pub(super) fn in_box_around(
        &self,
        points: &[MapVertex],
    ) -> impl Iterator<Item = &SectorLine> {
        self.grid
            .in_box_around(points.iter().copied())
            .into_iter()
            .filter_map(|index| self.lines.get(index))
    }

    /// The sector most rays from `point` meet first, or `None` in the void.
    pub(super) fn surrounding(&self, point: MapVertex) -> Option<usize> {
        self.surrounding_past(point, |_| true)
    }

    /// Like [`Self::surrounding`], for rays that only `stops` hold up.
    pub(super) fn surrounding_past(
        &self,
        point: MapVertex,
        stops: impl Fn(&SectorLine) -> bool,
    ) -> Option<usize> {
        let mut votes = HashMap::<usize, u32>::new();
        for ray in 0..RAYS {
            for sector in self.first_met(point, ray, &stops) {
                let count = votes.entry(sector).or_default();
                *count += 1;
                if *count * 2 > RAYS {
                    return Some(sector);
                }
            }
        }
        None
    }

    /// Whether `point` lies outside every sector, as in the rock around a map.
    pub(super) fn is_void(&self, point: MapVertex) -> bool {
        (0..RAYS)
            .filter(|ray| !self.first_met(point, *ray, |_| true).is_empty())
            .nth((RAYS - VOID_RAYS) as usize)
            .is_none()
    }

    /// Sectors facing `point` on the nearest lines a ray meets; coincident
    /// lines can name several.
    pub(super) fn first_met(
        &self,
        point: MapVertex,
        ray: u32,
        stops: impl Fn(&SectorLine) -> bool,
    ) -> BTreeSet<usize> {
        let angle = RAY_OFFSET + TAU * f64::from(ray) / f64::from(RAYS);
        let (sin, cos) = angle.sin_cos();
        for reach in self.grid.reaches(point) {
            let end = MapVertex {
                x: point.x + cos * reach,
                y: point.y + sin * reach,
            };
            let near = self
                .grid
                .along(point, end)
                .into_iter()
                .filter_map(|index| self.lines.get(index))
                .filter(|line| stops(line));
            let (distance, facing) = first_crossed(point, (sin, cos), near);
            if distance + COINCIDENT <= reach {
                return facing;
            }
        }
        BTreeSet::new()
    }
}

/// Distance along a ray to the first of `lines` it meets, and the sectors that
/// face `point` there.
fn first_crossed<'a>(
    point: MapVertex,
    direction: (f64, f64),
    lines: impl Iterator<Item = &'a SectorLine>,
) -> (f64, BTreeSet<usize>) {
    let mut nearest = f64::INFINITY;
    let mut facing = BTreeSet::new();
    for line in lines {
        let Some((distance, sector)) = crossing(point, direction, line) else {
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

/// Distance along a ray to a line and the sector on the side it meets.
fn crossing(
    point: MapVertex,
    (sin, cos): (f64, f64),
    line: &SectorLine,
) -> Option<(f64, Option<usize>)> {
    // Distances of both ends from the ray's line.
    let off = |at: MapVertex| (at.x - point.x) * sin - (at.y - point.y) * cos;
    let (start, end) = (off(line.start), off(line.end));
    if (start < 0.0) == (end < 0.0) {
        return None;
    }
    let along = |at: MapVertex| (at.x - point.x) * cos + (at.y - point.y) * sin;
    let (from, to) = (along(line.start), along(line.end));
    let distance = from + (to - from) * start / (start - end);
    (distance > 0.0)
        .then_some((distance, if start < end { line.front } else { line.back }))
}

#[cfg(test)]
mod tests;
