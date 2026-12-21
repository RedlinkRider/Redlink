//! The actors filed under the blockmap block their center is in.

use super::MapPoint;
use std::collections::BTreeMap;

/// The most blocks per axis the dense grid spans: a map within the 16-bit
/// coordinates of the binary format needs at most 512.
const MAX_GRID_BLOCKS: i64 = 512;

/// Actor slots by block: a dense grid over the map's blocks, as the
/// original's `blocklinks` array, and a map for blocks outside it.
#[derive(Clone, Debug)]
pub(super) struct BlockLinks {
    origin: MapPoint,
    columns: i64,
    rows: i64,
    grid: Vec<Vec<usize>>,
    outside: BTreeMap<(i64, i64), Vec<usize>>,
}

impl BlockLinks {
    /// Links counted from `origin`, with a grid of `columns` by `rows`.
    pub(super) fn new(origin: MapPoint, (columns, rows): (i64, i64)) -> Self {
        let columns = columns.clamp(0, MAX_GRID_BLOCKS);
        let rows = rows.clamp(0, MAX_GRID_BLOCKS);
        let cells = usize::try_from(columns * rows).unwrap_or_default();
        Self {
            origin,
            columns,
            rows,
            grid: vec![Vec::new(); cells],
            outside: BTreeMap::new(),
        }
    }

    /// Empty links counted from `origin`, with the same grid.
    #[cfg(test)]
    pub(super) fn with_origin(&self, origin: MapPoint) -> Self {
        Self::new(origin, (self.columns, self.rows))
    }

    pub(super) fn block(&self, position: MapPoint) -> (i64, i64) {
        crate::level::runtime::blockmap::block_of(self.origin, position)
    }

    fn cell(&self, (x, y): (i64, i64)) -> Option<usize> {
        ((0..self.columns).contains(&x) && (0..self.rows).contains(&y))
            .then(|| usize::try_from(y * self.columns + x).ok())
            .flatten()
    }

    /// The slots linked to `block`.
    pub(super) fn get(&self, block: (i64, i64)) -> &[usize] {
        let slots = match self.cell(block) {
            Some(cell) => self.grid.get(cell),
            None => self.outside.get(&block),
        };
        slots.map_or(&[], Vec::as_slice)
    }

    pub(super) fn link(&mut self, block: (i64, i64), slot: usize) {
        let cell = self.cell(block);
        if let Some(slots) = cell.and_then(|cell| self.grid.get_mut(cell)) {
            slots.push(slot);
        } else {
            self.outside.entry(block).or_default().push(slot);
        }
    }

    /// Unlinks `slot`. Emptied blocks keep their storage, so relinking there
    /// later does not allocate.
    pub(super) fn unlink(&mut self, block: (i64, i64), slot: usize) {
        let slots = match self.cell(block) {
            Some(cell) => self.grid.get_mut(cell),
            None => self.outside.get_mut(&block),
        };
        if let Some(slots) = slots {
            slots.retain(|&linked| linked != slot);
        }
    }
}
