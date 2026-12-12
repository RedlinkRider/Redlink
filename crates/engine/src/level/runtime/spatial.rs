use std::collections::BTreeMap;

use redlink_resources::{MapNode, MapNodeChild};

use super::{
    MapPoint, RuntimeLevel, RuntimeLine, RuntimeLookupError, RuntimeMapError,
    RuntimeNode, RuntimeSectorId, RuntimeThing,
};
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
const MAX_GRID_CELLS_PER_LINE: i64 = 4_096;
/// Line indices a query holds without allocating: more than a body-sized
/// box meets in ordinary maps.
const INLINE_LINE_CANDIDATES: usize = 64;

/// Linedef indices found by a spatial query, kept inline up to
/// [`INLINE_LINE_CANDIDATES`] so the common query allocates nothing.
#[derive(Clone)]
pub struct LineCandidates {
    inline: [usize; INLINE_LINE_CANDIDATES],
    len: usize,
    /// Every index once the inline array overflows.
    spilled: Vec<usize>,
}

impl LineCandidates {
    const fn new() -> Self {
        Self {
            inline: [0; INLINE_LINE_CANDIDATES],
            len: 0,
            spilled: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, index: usize) {
        if self.spilled.is_empty() {
            if let Some(slot) = self.inline.get_mut(self.len) {
                *slot = index;
                self.len += 1;
                return;
            }
            self.spilled.extend_from_slice(&self.inline);
        }
        self.spilled.push(index);
    }

    pub(super) fn sort_and_dedup(&mut self) {
        if !self.spilled.is_empty() {
            self.spilled.sort_unstable();
            self.spilled.dedup();
            return;
        }
        let Some(indices) = self.inline.get_mut(..self.len) else { return };
        indices.sort_unstable();
        let mut kept = 0_usize;
        let mut previous = None;
        for read in 0..indices.len() {
            let Some(&index) = indices.get(read) else { break };
            if previous == Some(index) {
                continue;
            }
            previous = Some(index);
            if let Some(slot) = indices.get_mut(kept) {
                *slot = index;
            }
            kept += 1;
        }
        self.len = kept;
    }
}

impl Default for LineCandidates {
    fn default() -> Self {
        Self::new()
    }
}

impl std::ops::Deref for LineCandidates {
    type Target = [usize];

    fn deref(&self) -> &[usize] {
        if self.spilled.is_empty() {
            self.inline.get(..self.len).unwrap_or_default()
        } else {
            &self.spilled
        }
    }
}

impl Extend<usize> for LineCandidates {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, indices: I) {
        for index in indices {
            self.push(index);
        }
    }
}

impl FromIterator<usize> for LineCandidates {
    fn from_iter<I: IntoIterator<Item = usize>>(indices: I) -> Self {
        let mut candidates = Self::new();
        candidates.extend(indices);
        candidates
    }
}

impl IntoIterator for LineCandidates {
    type Item = usize;
    type IntoIter = LineCandidatesIter;

    fn into_iter(self) -> LineCandidatesIter {
        LineCandidatesIter { candidates: self, next: 0 }
    }
}

/// The indices of [`LineCandidates`], in order.
pub struct LineCandidatesIter {
    candidates: LineCandidates,
    next: usize,
}

impl Iterator for LineCandidatesIter {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let index = self.candidates.get(self.next).copied()?;
        self.next += 1;
        Some(index)
    }
}

impl PartialEq for LineCandidates {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl<const N: usize> PartialEq<[usize; N]> for LineCandidates {
    fn eq(&self, other: &[usize; N]) -> bool {
        **self == *other
    }
}

impl std::fmt::Debug for LineCandidates {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_list().entries(self.iter()).finish()
    }
}

impl RuntimeLevel {
    /// Returns indices of linedef candidates overlapping an axis-aligned
    /// query box. Results are deduplicated and in ascending linedef order.
    pub(crate) fn line_candidates(
        &self,
        min: MapPoint,
        max: MapPoint,
    ) -> LineCandidates {
        let Some((min_x, max_x, min_y, max_y)) = grid_bounds(min, max) else {
            return (0..self.lines.len()).collect();
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            return (0..self.lines.len()).collect();
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            return (0..self.lines.len()).collect();
        }
        let mut found: LineCandidates =
            self.overflow_lines.iter().copied().collect();
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                if let Some(indices) = self.line_grid.get(&(x, y)) {
                    found.extend(indices.iter().copied());
                }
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
        if !self.thing_collision_enabled {
            return Vec::new();
        }
        let Some((min_x, max_x, min_y, max_y)) = grid_bounds(min, max) else {
            return self
                .things
                .iter()
                .filter(|thing| {
                    is_interactive_thing(thing.type_id)
                        && self.thing_spawned(thing.id)
                })
                .collect();
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            return self
                .things
                .iter()
                .filter(|thing| {
                    is_interactive_thing(thing.type_id)
                        && self.thing_spawned(thing.id)
                })
                .collect();
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            return self
                .things
                .iter()
                .filter(|thing| {
                    is_interactive_thing(thing.type_id)
                        && self.thing_spawned(thing.id)
                })
                .collect();
        }
        let mut found = self.overflow_blocking_things.clone();
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                if let Some(indices) = self.thing_grid.get(&(x, y)) {
                    found.extend_from_slice(indices);
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .filter_map(|index| self.things.get(index))
            .filter(|thing| self.thing_spawned(thing.id))
            .collect()
    }

    /// Finds the sector containing a finite horizontal point through the BSP.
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
}

const GRID_CELL_SIZE: f64 = 128.0;

fn cell(value: f64) -> Option<i32> {
    let cell = (value / GRID_CELL_SIZE).floor();
    (cell.is_finite()
        && cell >= f64::from(i32::MIN)
        && cell <= f64::from(i32::MAX))
    .then_some(cell as i32)
}

fn grid_bounds(min: MapPoint, max: MapPoint) -> Option<(i32, i32, i32, i32)> {
    let min_x = cell(min.x.min(max.x))?;
    let max_x = cell(min.x.max(max.x))?;
    let min_y = cell(min.y.min(max.y))?;
    let max_y = cell(min.y.max(max.y))?;
    Some((min_x, max_x, min_y, max_y))
}

fn grid_cell_count(
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
) -> Option<i64> {
    let width =
        i64::from(max_x).checked_sub(i64::from(min_x))?.checked_add(1)?;
    let height =
        i64::from(max_y).checked_sub(i64::from(min_y))?.checked_add(1)?;
    width.checked_mul(height)
}

pub(super) fn build_line_grid(lines: &[RuntimeLine]) -> (LineGrid, Vec<usize>) {
    let mut grid = BTreeMap::new();
    let mut overflow_lines = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((min_x, max_x, min_y, max_y)) =
            grid_bounds(line.start, line.end)
        else {
            overflow_lines.push(index);
            continue;
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            overflow_lines.push(index);
            continue;
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            overflow_lines.push(index);
            continue;
        }
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                grid.entry((x, y)).or_insert_with(Vec::new).push(index);
            }
        }
    }
    (CellGrid::from_cells(grid), overflow_lines)
}

pub(super) fn build_thing_grid(
    things: &[RuntimeThing],
    format: redlink_resources::MapFormat,
) -> (ThingGrid, Vec<usize>) {
    let mut grid = BTreeMap::<(i32, i32), Vec<usize>>::new();
    let mut overflow = Vec::new();
    if format != redlink_resources::MapFormat::Doom {
        return (ThingGrid::new(), overflow);
    }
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
        let min = MapPoint {
            x: thing.position.x - radius,
            y: thing.position.y - radius,
        };
        let max = MapPoint {
            x: thing.position.x + radius,
            y: thing.position.y + radius,
        };
        let Some((min_x, max_x, min_y, max_y)) = grid_bounds(min, max) else {
            overflow.push(index);
            continue;
        };
        let Some(cell_count) = grid_cell_count(min_x, max_x, min_y, max_y)
        else {
            overflow.push(index);
            continue;
        };
        if cell_count > MAX_GRID_CELLS_PER_LINE {
            overflow.push(index);
            continue;
        }
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                grid.entry((x, y)).or_default().push(index);
            }
        }
    }
    (CellGrid::from_cells(grid), overflow)
}

fn is_interactive_thing(type_id: u16) -> bool {
    doom_thing_appearance(type_id).is_some_and(|appearance| {
        appearance.blocking || appearance.kind == DoomThingKind::Pickup
    })
}

pub(super) fn runtime_node(node: MapNode) -> RuntimeNode {
    RuntimeNode {
        origin: MapPoint { x: f64::from(node.x), y: f64::from(node.y) },
        direction: MapPoint { x: f64::from(node.dx), y: f64::from(node.dy) },
        right: node.right,
        left: node.left,
    }
}

pub(super) fn validate_bsp(
    nodes: &[RuntimeNode],
    subsector_count: usize,
) -> Result<(), RuntimeMapError> {
    if nodes.is_empty() {
        return if subsector_count == 1 {
            Ok(())
        } else {
            Err(RuntimeMapError::MissingBspRoot { subsectors: subsector_count })
        };
    }
    for (index, node) in nodes.iter().enumerate() {
        if node.direction.x == 0.0 && node.direction.y == 0.0 {
            return Err(RuntimeMapError::ZeroLengthBspPartition {
                node: index,
            });
        }
        for child in [node.right, node.left] {
            match child {
                MapNodeChild::Node(child) if child >= nodes.len() => {
                    return Err(RuntimeMapError::MissingBspChild {
                        node: index,
                        kind: "node",
                        index: child,
                    });
                }
                MapNodeChild::Subsector(child) if child >= subsector_count => {
                    return Err(RuntimeMapError::MissingBspChild {
                        node: index,
                        kind: "subsector",
                        index: child,
                    });
                }
                _ => {}
            }
        }
    }
    let mut states = vec![0_u8; nodes.len()];
    let mut stack = vec![(nodes.len() - 1, false)];
    while let Some((index, leaving)) = stack.pop() {
        let state =
            *states.get(index).ok_or(RuntimeMapError::MissingBspChild {
                node: index,
                kind: "node",
                index,
            })?;
        if leaving {
            *states.get_mut(index).ok_or(
                RuntimeMapError::MissingBspChild {
                    node: index,
                    kind: "node",
                    index,
                },
            )? = 2;
            continue;
        }
        match state {
            1 => return Err(RuntimeMapError::BspCycle { node: index }),
            2 => continue,
            _ => {}
        }
        *states.get_mut(index).ok_or(RuntimeMapError::MissingBspChild {
            node: index,
            kind: "node",
            index,
        })? = 1;
        stack.push((index, true));
        let node =
            nodes.get(index).ok_or(RuntimeMapError::MissingBspChild {
                node: index,
                kind: "node",
                index,
            })?;
        for child in [node.right, node.left] {
            if let MapNodeChild::Node(child) = child {
                stack.push((child, false));
            }
        }
    }
    Ok(())
}

pub(super) fn point_subsector(
    nodes: &[RuntimeNode],
    subsector_count: usize,
    point: MapPoint,
) -> Result<usize, RuntimeLookupError> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return Err(RuntimeLookupError::NonFinitePoint);
    }
    if nodes.is_empty() {
        return (subsector_count == 1)
            .then_some(0)
            .ok_or(RuntimeLookupError::InvalidBspTraversal);
    }
    let mut child = MapNodeChild::Node(nodes.len() - 1);
    for _ in 0..=nodes.len() {
        match child {
            MapNodeChild::Subsector(index) => {
                return (index < subsector_count)
                    .then_some(index)
                    .ok_or(RuntimeLookupError::InvalidBspTraversal);
            }
            MapNodeChild::Node(index) => {
                let node = nodes
                    .get(index)
                    .ok_or(RuntimeLookupError::InvalidBspTraversal)?;
                // Positive is the partition's right-hand (front) side, the
                // same orientation geometry reconstruction clips with. A
                // point exactly on the partition belongs to the back child,
                // as in classic Doom.
                let side = (point.x - node.origin.x) * node.direction.y
                    - (point.y - node.origin.y) * node.direction.x;
                child = if side > 0.0 { node.right } else { node.left };
            }
        }
    }
    Err(RuntimeLookupError::InvalidBspTraversal)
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
