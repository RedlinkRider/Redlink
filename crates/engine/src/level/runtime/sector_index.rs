//! Which lines a sector has and which sectors a tag has.
//!
//! Neither changes during a level, so nobody has to go through the whole map
//! for them.

use std::collections::BTreeMap;

use super::{RuntimeLine, RuntimeSector, RuntimeSectorId};

#[derive(Clone, Debug, Default)]
pub(super) struct SectorIndex {
    /// By sector: every line with it on a side, once and in line order.
    /// Source: `sector_t::lines`.
    lines: Vec<Vec<usize>>,
    /// The sectors of each tag, in sector order.
    by_tag: BTreeMap<i32, Vec<RuntimeSectorId>>,
}

impl SectorIndex {
    pub(super) fn new(
        lines: &[RuntimeLine],
        sectors: &[RuntimeSector],
    ) -> Self {
        let mut index =
            Self { lines: vec![Vec::new(); sectors.len()], ..Self::default() };
        for (number, line) in lines.iter().enumerate() {
            let back = line.back.filter(|_| line.back != line.front);
            for sector in [line.front, back].into_iter().flatten() {
                if let Some(own) = index.lines.get_mut(sector.0) {
                    own.push(number);
                }
            }
        }
        for (number, sector) in sectors.iter().enumerate() {
            let tagged = index.by_tag.entry(sector.tag).or_default();
            tagged.push(RuntimeSectorId(number));
        }
        index
    }

    pub(super) fn lines_around(&self, sector: RuntimeSectorId) -> &[usize] {
        self.lines.get(sector.0).map_or(&[], Vec::as_slice)
    }

    pub(super) fn with_tag(
        &self,
        tag: i32,
    ) -> impl Iterator<Item = RuntimeSectorId> + '_ {
        self.by_tag.get(&tag).into_iter().flatten().copied()
    }
}
