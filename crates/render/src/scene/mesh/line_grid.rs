//! An index of line segments by the map area they pass through, so that
//! looking for nearby lines does not visit every line of a large map.

use redlink_resources::MapVertex;

/// Width of a cell in map units, as a blockmap block's.
const CELL: f64 = 128.0;

/// How far around a segment it is also listed, for rounded SEG ends that lie
/// off their linedef.
const MARGIN: f64 = 2.0;

/// Indices of line segments by the square cells they pass through.
///
/// Lookups can name segments that don't match, but never miss one that does.
pub(super) struct LineGrid {
    low: MapVertex,
    high: MapVertex,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<usize>>,
}

impl LineGrid {
    pub(super) fn new(
        segments: impl Iterator<Item = (MapVertex, MapVertex)> + Clone,
    ) -> Self {
        let ends = segments.clone().flat_map(|(start, end)| [start, end]);
        let (low, high) =
            bounds(ends).unwrap_or([MapVertex { x: 0.0, y: 0.0 }; 2].into());
        let count = |size: f64| (size / CELL) as usize + 1;
        let (columns, rows) = (count(high.x - low.x), count(high.y - low.y));
        let mut grid = Self {
            low,
            high,
            columns,
            rows,
            cells: vec![Vec::new(); columns * rows],
        };
        for (index, (start, end)) in segments.enumerate() {
            for cell in grid.cells_along(start, end) {
                if let Some(listed) = grid.cells.get_mut(cell) {
                    listed.push(index);
                }
            }
        }
        grid
    }

    /// Segments that may touch the box around `points`, in ascending order.
    pub(super) fn in_box_around(
        &self,
        points: impl IntoIterator<Item = MapVertex>,
    ) -> Vec<usize> {
        let Some((low, high)) = bounds(points) else { return Vec::new() };
        let cells = (self.row(low.y)..=self.row(high.y)).flat_map(|row| {
            (self.column(low.x)..=self.column(high.x))
                .map(move |column| row * self.columns + column)
        });
        self.listed(cells)
    }

    /// Segments that may cross the one from `start` to `end`, in ascending
    /// order.
    pub(super) fn along(&self, start: MapVertex, end: MapVertex) -> Vec<usize> {
        self.listed(self.cells_along(start, end))
    }

    /// Distances to search from `point`, doubling until they pass the farthest
    /// segment.
    pub(super) fn reaches(
        &self,
        point: MapVertex,
    ) -> impl Iterator<Item = f64> + use<> {
        let away = |low: f64, high: f64, at: f64| (at - low).max(high - at);
        let farthest = away(self.low.x, self.high.x, point.x).hypot(away(
            self.low.y,
            self.high.y,
            point.y,
        )) + MARGIN;
        std::iter::successors(Some(CELL), move |reach| {
            (*reach <= farthest).then_some(reach * 2.0)
        })
    }

    fn listed(&self, cells: impl IntoIterator<Item = usize>) -> Vec<usize> {
        let mut found: Vec<_> = cells
            .into_iter()
            .filter_map(|cell| self.cells.get(cell))
            .flatten()
            .copied()
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Cells the segment from `start` to `end` passes through or near.
    fn cells_along(&self, start: MapVertex, end: MapVertex) -> Vec<usize> {
        let (from, to) =
            if start.x <= end.x { (start, end) } else { (end, start) };
        let width = to.x - from.x;
        let y_at = |x: f64| {
            from.y + (to.y - from.y) * ((x - from.x) / width).clamp(0.0, 1.0)
        };
        let mut cells = Vec::new();
        for column in self.column(from.x - MARGIN)..=self.column(to.x + MARGIN)
        {
            // The border columns also stand for everything beyond them.
            let left = self.low.x + column as f64 * CELL;
            let left = if column == 0 { from.x } else { left - MARGIN };
            let right = if column + 1 == self.columns {
                to.x
            } else {
                self.low.x + (column + 1) as f64 * CELL + MARGIN
            };
            let (first, second) = if width > 0.0 {
                (y_at(left), y_at(right))
            } else {
                (from.y, to.y)
            };
            let rows = self.row(first.min(second) - MARGIN)
                ..=self.row(first.max(second) + MARGIN);
            cells.extend(rows.map(|row| row * self.columns + column));
        }
        cells
    }

    fn column(&self, x: f64) -> usize {
        (((x - self.low.x) / CELL) as usize).min(self.columns - 1)
    }

    fn row(&self, y: f64) -> usize {
        (((y - self.low.y) / CELL) as usize).min(self.rows - 1)
    }
}

/// Lowest and highest coordinates of `points`.
fn bounds(
    points: impl IntoIterator<Item = MapVertex>,
) -> Option<(MapVertex, MapVertex)> {
    points.into_iter().map(|point| (point, point)).reduce(
        |(low, high), (point, _)| {
            (
                MapVertex { x: low.x.min(point.x), y: low.y.min(point.y) },
                MapVertex { x: high.x.max(point.x), y: high.y.max(point.y) },
            )
        },
    )
}

#[cfg(test)]
mod tests;
