//! The 128-unit cell grids that find lines and things near a box.

use std::collections::BTreeMap;

use super::{MapPoint, RuntimeLine, RuntimeThing};
use crate::things::{DoomThingKind, doom_thing_appearance};

pub(super) type LineGrid = CellGrid;
pub(super) type ThingGrid = CellGrid;

/// The most cells a dense [`CellGrid`] holds: a map within the 16-bit
/// coordinates of the binary format needs at most 512 by 512.
const MAX_DENSE_CELLS: usize = 1 << 20;

/// Indices by 128-unit cell, in a dense array over the cells in use, or in
/// a map when they spread too far for one.
#[derive(Clone, Debug, Default)]
pub(super) struct CellGrid {
    min: (i32, i32),
    columns: usize,
    rows: usize,
    dense: Vec<Vec<usize>>,
    sparse: BTreeMap<(i32, i32), Vec<usize>>,
}

impl CellGrid {
    pub(super) fn new() -> Self {
        Self::default()
    }

    fn from_cells(cells: BTreeMap<(i32, i32), Vec<usize>>) -> Self {
        let bounds = cells.keys().fold(
            None::<((i32, i32), (i32, i32))>,
            |bounds, &(x, y)| {
                Some(match bounds {
                    None => ((x, y), (x, y)),
                    Some(((min_x, min_y), (max_x, max_y))) => (
                        (min_x.min(x), min_y.min(y)),
                        (max_x.max(x), max_y.max(y)),
                    ),
                })
            },
        );
        let Some((min, max)) = bounds else { return Self::new() };
        let span = |low: i32, high: i32| {
            usize::try_from(i64::from(high) - i64::from(low) + 1).ok()
        };
        let (Some(columns), Some(rows)) =
            (span(min.0, max.0), span(min.1, max.1))
        else {
            return Self { sparse: cells, ..Self::new() };
        };
        if columns.checked_mul(rows).is_none_or(|area| area > MAX_DENSE_CELLS) {
            return Self { sparse: cells, ..Self::new() };
        }
        let mut grid = Self {
            min,
            columns,
            rows,
            dense: vec![Vec::new(); columns * rows],
            ..Self::new()
        };
        for (cell, indices) in cells {
            if let Some(slot) =
                grid.index(cell).and_then(|i| grid.dense.get_mut(i))
            {
                *slot = indices;
            }
        }
        grid
    }

    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        let column =
            usize::try_from(i64::from(x) - i64::from(self.min.0)).ok()?;
        let row = usize::try_from(i64::from(y) - i64::from(self.min.1)).ok()?;
        (column < self.columns && row < self.rows)
            .then(|| row * self.columns + column)
    }

    /// The indices in `cell`, if any.
    pub(super) fn get(&self, &cell: &(i32, i32)) -> Option<&Vec<usize>> {
        if self.dense.is_empty() {
            return self.sparse.get(&cell);
        }
        self.dense.get(self.index(cell)?)
    }
}

const MAX_GRID_CELLS_PER_BOX: i64 = 4_096;

pub(super) const GRID_CELL_SIZE: f64 = 128.0;

pub(super) fn cell(value: f64) -> Option<i32> {
    let cell = (value / GRID_CELL_SIZE).floor();
    (cell.is_finite()
        && cell >= f64::from(i32::MIN)
        && cell <= f64::from(i32::MAX))
    .then_some(cell as i32)
}

pub(super) fn grid_bounds(
    min: MapPoint,
    max: MapPoint,
) -> Option<(i32, i32, i32, i32)> {
    let min_x = cell(min.x.min(max.x))?;
    let max_x = cell(min.x.max(max.x))?;
    let min_y = cell(min.y.min(max.y))?;
    let max_y = cell(min.y.max(max.y))?;
    Some((min_x, max_x, min_y, max_y))
}

/// The cells of the box between two corners, or `None` when there are too many
/// to visit or a corner lies outside the grid's range.
pub(super) fn grid_cells(
    min: MapPoint,
    max: MapPoint,
) -> Option<impl Iterator<Item = (i32, i32)>> {
    let (min_x, max_x, min_y, max_y) = grid_bounds(min, max)?;
    let width = i64::from(max_x) - i64::from(min_x) + 1;
    let height = i64::from(max_y) - i64::from(min_y) + 1;
    (width.checked_mul(height)? <= MAX_GRID_CELLS_PER_BOX).then(|| {
        (min_x..=max_x).flat_map(move |x| (min_y..=max_y).map(move |y| (x, y)))
    })
}

pub(super) fn build_line_grid(lines: &[RuntimeLine]) -> (LineGrid, Vec<usize>) {
    let mut grid = BTreeMap::new();
    let mut overflow_lines = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(cells) = grid_cells(line.start, line.end) else {
            overflow_lines.push(index);
            continue;
        };
        for cell in cells {
            grid.entry(cell).or_insert_with(Vec::new).push(index);
        }
    }
    (CellGrid::from_cells(grid), overflow_lines)
}

pub(super) fn build_thing_grid(
    things: &[RuntimeThing],
) -> (ThingGrid, Vec<usize>) {
    let mut grid = BTreeMap::<(i32, i32), Vec<usize>>::new();
    let mut overflow = Vec::new();
    for (index, thing) in things.iter().enumerate() {
        let Some(appearance) = doom_thing_appearance(thing.type_id)
            .filter(|_| is_interactive_thing(thing.type_id))
        else {
            continue;
        };
        let radius = if appearance.blocking {
            f64::from(appearance.blocking_radius)
        } else {
            20.0
        };
        let (min, max) = thing.position.box_around(radius);
        let Some(cells) = grid_cells(min, max) else {
            overflow.push(index);
            continue;
        };
        for cell in cells {
            grid.entry(cell).or_default().push(index);
        }
    }
    (CellGrid::from_cells(grid), overflow)
}

pub(super) fn is_interactive_thing(type_id: u16) -> bool {
    doom_thing_appearance(type_id).is_some_and(|appearance| {
        appearance.blocking || appearance.kind == DoomThingKind::Pickup
    })
}

#[cfg(test)]
mod tests {
    use super::{BTreeMap, CellGrid};

    fn grid(cells: &[((i32, i32), usize)]) -> CellGrid {
        let mut map = BTreeMap::<_, Vec<_>>::new();
        for &(cell, index) in cells {
            map.entry(cell).or_default().push(index);
        }
        CellGrid::from_cells(map)
    }

    #[test]
    fn a_cell_grid_finds_cells_on_both_sides_of_zero_and_nothing_else() {
        let grid = grid(&[((-3, 2), 7), ((5, -1), 9), ((5, -1), 4)]);
        assert!(!grid.dense.is_empty());
        assert_eq!(grid.get(&(-3, 2)), Some(&vec![7]));
        assert_eq!(grid.get(&(5, -1)), Some(&vec![9, 4]));
        assert_eq!(grid.get(&(0, 0)), Some(&vec![]));
        assert_eq!(grid.get(&(6, -1)), None);
        assert_eq!(grid.get(&(-4, 2)), None);
    }

    #[test]
    fn cells_spread_too_far_for_an_array_stay_in_a_map() {
        let grid = grid(&[((i32::MIN, 0), 1), ((i32::MAX, 0), 2)]);
        assert!(grid.dense.is_empty());
        assert_eq!(grid.get(&(i32::MIN, 0)), Some(&vec![1]));
        assert_eq!(grid.get(&(i32::MAX, 0)), Some(&vec![2]));
        assert_eq!(grid.get(&(0, 0)), None);
        assert_eq!(CellGrid::new().get(&(0, 0)), None);
    }
}
