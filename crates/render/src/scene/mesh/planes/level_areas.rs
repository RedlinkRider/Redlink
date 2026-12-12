//! Finds the areas of a map whose floor or ceiling is level, and their borders.

use std::collections::{BTreeMap, BTreeSet};

use redlink_resources::{MapLinedef, MapSector, MapSidedef, MapVertex};

use super::free_standing::joined_lines;
use super::{PlaneKind, SKY_FLAT};

/// A line at the border of an area, which lies on its right.
pub(super) struct Edge<'a> {
    pub(super) linedef: usize,
    pub(super) start: MapVertex,
    pub(super) end: MapVertex,
    pub(super) near: &'a MapSidedef,
    pub(super) far: Option<&'a MapSidedef>,
}

/// Lines of an area's border that are joined at their vertices.
pub(super) struct Border<'a>(pub(super) Vec<Edge<'a>>);

/// The closed loops that bound an area from outside.
pub(super) struct Outline(Vec<[MapVertex; 2]>);

impl Border<'_> {
    /// `None` for the border of a hole in an area, or one with a gap.
    pub(super) fn outline(&self) -> Option<Outline> {
        let sorted = |point: fn(&Edge) -> MapVertex| {
            let mut points: Vec<_> = self.0.iter().map(point).collect();
            points.sort_by(|a, b| {
                a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y))
            });
            points
        };
        let closed = sorted(|edge| edge.start) == sorted(|edge| edge.end);
        let lines = self.0.iter().map(|edge| [edge.start, edge.end]);
        let outline = Outline(lines.collect());
        (closed && outline.area() > 0.0).then_some(outline)
    }
}

impl Outline {
    /// Area, negative for an outline around a hole.
    fn area(&self) -> f64 {
        let twice: f64 = self
            .0
            .iter()
            .map(|[start, end]| end.x * start.y - start.x * end.y)
            .sum();
        twice / 2.0
    }

    /// Width of a long strip with this area and circumference.
    pub(super) fn strip_width(&self) -> f64 {
        let circumference: f64 = self
            .0
            .iter()
            .map(|[start, end]| (end.x - start.x).hypot(end.y - start.y))
            .sum();
        2.0 * self.area() / circumference
    }

    /// Greatest distance between two corners.
    pub(super) fn diameter(&self) -> f64 {
        let corners = || self.0.iter().map(|[start, _]| start);
        corners()
            .flat_map(|a| corners().map(|b| (a.x - b.x).hypot(a.y - b.y)))
            .fold(0.0, f64::max)
    }

    pub(super) fn contains(&self, point: MapVertex) -> bool {
        let crossed = self.0.iter().filter(|[start, end]| {
            (start.y > point.y) != (end.y > point.y)
                && point.x
                    < start.x
                        + (point.y - start.y) * (end.x - start.x)
                            / (end.y - start.y)
        });
        crossed.count() % 2 == 1
    }
}

/// The borders of every area whose planes of `kind` are level. Skies are
/// level with each other; a moving sector is level with no other.
pub(super) fn borders<'a>(
    lines: &[MapLinedef],
    sides: &'a [MapSidedef],
    sectors: &[MapSector],
    vertices: &[MapVertex],
    moving: &BTreeSet<usize>,
    kind: PlaneKind,
) -> Vec<Border<'a>> {
    let side = |index: Option<usize>| sides.get(index?);
    let areas = areas(lines, sides, sectors, moving, kind);
    let area = |side: &MapSidedef| areas.get(side.sector).copied();
    let mut by_area: BTreeMap<usize, (Vec<MapLinedef>, Vec<Edge>)> =
        BTreeMap::new();
    for (linedef, line) in lines.iter().enumerate() {
        let (front, back) = (side(line.front), side(line.back));
        if front.and_then(area) == back.and_then(area) {
            continue;
        }
        let (Some(&start), Some(&end)) =
            (vertices.get(line.start), vertices.get(line.end))
        else {
            continue;
        };
        for (near, far, start, end) in
            [(front, back, start, end), (back, front, end, start)]
        {
            if let Some(near) = near
                && let Some(area) = area(near)
            {
                let (lines, edges) = by_area.entry(area).or_default();
                lines.push(*line);
                edges.push(Edge { linedef, start, end, near, far });
            }
        }
    }
    let mut borders = Vec::new();
    for (lines, edges) in by_area.into_values() {
        let mut joined: BTreeMap<usize, Vec<Edge>> = BTreeMap::new();
        for (edge, group) in
            edges.into_iter().zip(joined_lines(&lines, vertices))
        {
            joined.entry(group).or_default().push(edge);
        }
        borders.extend(joined.into_values().map(Border));
    }
    borders
}

/// The area of each sector, named by its first sector.
fn areas(
    lines: &[MapLinedef],
    sides: &[MapSidedef],
    sectors: &[MapSector],
    moving: &BTreeSet<usize>,
    kind: PlaneKind,
) -> Vec<usize> {
    let height = |sector: &MapSector| match kind {
        PlaneKind::Floor => Some(sector.floor_height),
        PlaneKind::Ceiling => sector
            .ceiling_flat
            .is_none_or(|flat| flat.as_str() != SKY_FLAT)
            .then_some(sector.ceiling_height),
    };
    let mut joined = vec![Vec::new(); sectors.len()];
    for line in lines {
        let sector = |side: Option<usize>| Some(sides.get(side?)?.sector);
        let (Some(front), Some(back)) = (sector(line.front), sector(line.back))
        else {
            continue;
        };
        let moves = front != back
            && (moving.contains(&front) || moving.contains(&back));
        if !moves
            && sectors.get(front).map(height) == sectors.get(back).map(height)
        {
            for (from, to) in [(front, back), (back, front)] {
                if let Some(joined) = joined.get_mut(from) {
                    joined.push(to);
                }
            }
        }
    }
    let mut areas = vec![usize::MAX; sectors.len()];
    for first in 0..sectors.len() {
        let mut open = vec![first];
        while let Some(sector) = open.pop() {
            if let Some(area) = areas.get_mut(sector)
                && *area == usize::MAX
            {
                *area = first;
                open.extend(joined.get(sector).into_iter().flatten());
            }
        }
    }
    areas
}
