//! The level's spatial queries: lines and things near a box or along a
//! trace, the sector at a point, and the box around each sector.

use super::bsp::point_subsector;
use super::grid::{
    GRID_CELL_SIZE, cell, grid_bounds, grid_cells, is_interactive_thing,
};
use super::line_candidates::LineCandidates;
use super::{
    MapPoint, RuntimeLevel, RuntimeLine, RuntimeLookupError, RuntimeSector,
    RuntimeSectorId, RuntimeThing,
};

impl RuntimeLevel {
    /// Returns indices of linedef candidates overlapping an axis-aligned
    /// query box. Results are deduplicated and in ascending linedef order.
    pub(crate) fn line_candidates(
        &self,
        min: MapPoint,
        max: MapPoint,
    ) -> LineCandidates {
        let Some(cells) = grid_cells(min, max) else {
            return (0..self.lines.len()).collect();
        };
        let mut found: LineCandidates =
            self.overflow_lines.iter().copied().collect();
        for cell in cells {
            if let Some(indices) = self.line_grid.get(&cell) {
                found.extend(indices.iter().copied());
            }
        }
        found.sort_and_dedup();
        found
    }

    /// Returns indices of linedef candidates in the grid cells the segment
    /// from `from` to `to` touches, as [`Self::line_candidates`] orders them.
    pub(crate) fn trace_line_candidates(
        &self,
        from: MapPoint,
        to: MapPoint,
    ) -> LineCandidates {
        let mut found: LineCandidates = self.trace_lines(from, to).collect();
        found.sort_and_dedup();
        found
    }

    /// The linedefs in the grid cells the segment from `from` to `to`
    /// touches, in no fixed order and possibly repeated.
    pub(crate) fn trace_lines(
        &self,
        from: MapPoint,
        to: MapPoint,
    ) -> impl Iterator<Item = usize> + '_ {
        let columns =
            grid_bounds(from, to).map(|(min_x, max_x, _, _)| min_x..=max_x);
        let all = if columns.is_none() { 0..self.lines.len() } else { 0..0 };
        let overflow = if columns.is_some() {
            self.overflow_lines.as_slice()
        } else {
            &[]
        };
        let (left, right) =
            if from.x <= to.x { (from, to) } else { (to, from) };
        let y_at = move |at: f64| {
            if right.x == left.x {
                left.y
            } else {
                left.y + (right.y - left.y) * (at - left.x) / (right.x - left.x)
            }
        };
        let cells = columns.into_iter().flatten().flat_map(move |x| {
            let (y0, y1) = if right.x == left.x {
                (left.y, right.y)
            } else {
                (
                    y_at((f64::from(x) * GRID_CELL_SIZE).max(left.x)),
                    y_at((f64::from(x + 1) * GRID_CELL_SIZE).min(right.x)),
                )
            };
            let rows = cell(y0.min(y1))
                .zip(cell(y0.max(y1)))
                .map(|(min_y, max_y)| min_y..=max_y);
            rows.into_iter().flatten().map(move |y| (x, y))
        });
        all.chain(overflow.iter().copied()).chain(
            cells
                .filter_map(|key| self.line_grid.get(&key))
                .flat_map(|indices| indices.iter().copied()),
        )
    }

    /// Returns nearby blocking map Things in stable map order.
    pub(crate) fn thing_candidates(
        &self,
        min: MapPoint,
        max: MapPoint,
    ) -> Vec<&RuntimeThing> {
        let Some(cells) = grid_cells(min, max) else {
            return self
                .things
                .iter()
                .filter(|thing| {
                    is_interactive_thing(self.definitions(), thing.type_id)
                        && self.thing_spawned(thing.id)
                        && !self.thing_is_loose(thing.id)
                })
                .collect();
        };
        let mut found = self.overflow_blocking_things.clone();
        for cell in cells {
            if let Some(indices) = self.thing_grid.get(&cell) {
                found.extend_from_slice(indices);
            }
        }
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .filter_map(|index| self.things.get(index))
            .filter(|thing| {
                self.thing_spawned(thing.id) && !self.thing_is_loose(thing.id)
            })
            .collect()
    }

    /// Finds the sector containing a finite horizontal point through the BSP. A
    /// point outside the map gets the sector the BSP leads to. At a node
    /// with a zero-length partition, lookup always follows the right child.
    /// See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns [`RuntimeLookupError`] for a point that is not finite, or a
    /// BSP without a sector there.
    pub fn point_sector(
        &self,
        point: MapPoint,
    ) -> Result<RuntimeSectorId, RuntimeLookupError> {
        let subsector =
            point_subsector(&self.nodes, self.subsector_sectors.len(), point)?;
        self.subsector_sectors
            .get(subsector)
            .copied()
            .ok_or(RuntimeLookupError::InvalidBspTraversal)
    }

    /// The sector containing `point`, if the lookup succeeds.
    pub(crate) fn sector_at(&self, point: MapPoint) -> Option<&RuntimeSector> {
        self.point_sector(point).ok().and_then(|sector| self.sector(sector))
    }
}

/// The smallest box around a sector's lines. Source: `blockbox`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SectorBox {
    pub(super) min: MapPoint,
    pub(super) max: MapPoint,
}

impl SectorBox {
    pub(super) fn center(self) -> MapPoint {
        MapPoint {
            x: self.min.x.midpoint(self.max.x),
            y: self.min.y.midpoint(self.max.y),
        }
    }

    const fn around(point: MapPoint) -> Self {
        Self { min: point, max: point }
    }

    fn include(&mut self, point: MapPoint) {
        self.min.x = self.min.x.min(point.x);
        self.min.y = self.min.y.min(point.y);
        self.max.x = self.max.x.max(point.x);
        self.max.y = self.max.y.max(point.y);
    }

    /// Whether a body of `radius` at `position` reaches into the box.
    pub(crate) fn is_near(&self, position: MapPoint, radius: f64) -> bool {
        position.x + radius >= self.min.x
            && position.x - radius <= self.max.x
            && position.y + radius >= self.min.y
            && position.y - radius <= self.max.y
    }
}

/// The box of every sector, `None` for one without lines.
pub(super) fn sector_boxes(
    lines: &[RuntimeLine],
    sector_count: usize,
) -> Vec<Option<SectorBox>> {
    let mut boxes = vec![None; sector_count];
    for line in lines {
        for sector in [line.front, line.back].into_iter().flatten() {
            let Some(slot) = boxes.get_mut(sector.0) else { continue };
            let bounds =
                slot.get_or_insert_with(|| SectorBox::around(line.start));
            bounds.include(line.start);
            bounds.include(line.end);
        }
    }
    boxes
}
