//! Sectors that lines give a colormap of their own.
//!
//! ID24's lines 2075 to 2081 color the sectors with their tag, the first from
//! the start of the level and the others when set off. Source: the ID24
//! specification.

use super::{LineCrossing, RuntimeLevel, RuntimeLine, RuntimeSector};
use crate::specials::LineAction;

/// Gives the sectors the colormaps they start the level with, each that of the
/// last line with its tag.
pub(super) fn start_sector_colormaps(
    lines: &[RuntimeLine],
    sectors: &mut [RuntimeSector],
) {
    for (index, line) in lines.iter().enumerate() {
        if line.special.action != LineAction::SetColormap
            || line.special.trigger.is_some()
            || line.tag == 0
        {
            continue;
        }
        for sector in sectors.iter_mut().filter(|it| it.tag == line.tag) {
            sector.colormap = Some(LineCrossing::at_front(index));
        }
    }
}

impl RuntimeLevel {
    /// Gives the sectors with the tag of the line that was set off its
    /// colormap, and returns how many there are.
    pub(crate) fn set_sector_colormaps(&mut self, by: LineCrossing) -> usize {
        let Some(tag) = self.line(by.line).map(|line| line.tag) else {
            return 0;
        };
        let tagged: Vec<_> = self.tagged_sectors(tag).collect();
        for &id in &tagged {
            if let Some(sector) = self.sector_mut(id) {
                sector.colormap = Some(by);
            }
        }
        tagged.len()
    }
}

#[cfg(test)]
mod tests;
