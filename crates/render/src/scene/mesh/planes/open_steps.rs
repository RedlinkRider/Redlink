//! Finds the planes that go on past steps without a texture.
//!
//! The original leaves such a step open: below its floor, or above its
//! ceiling, the plane of the sector behind shows up to the step's foot.
//! Nothing shows above a sky.

use std::collections::BTreeSet;

use redlink_resources::{MapLinedef, MapSector, MapSidedef};

use super::SKY_FLAT;
use super::free_standing::ShownPlanes;

/// For each sector, those on the open side of its untextured steps.
pub(super) struct OpenSteps {
    floors: Vec<BTreeSet<usize>>,
    ceilings: Vec<BTreeSet<usize>>,
}

impl OpenSteps {
    pub(super) fn new(
        lines: &[MapLinedef],
        sides: &[MapSidedef],
        sectors: &[MapSector],
        moving: &BTreeSet<usize>,
    ) -> Self {
        let mut floors = vec![BTreeSet::new(); sectors.len()];
        let mut ceilings = floors.clone();
        let side = |index: Option<usize>| sides.get(index?);
        for line in lines {
            let (Some(front), Some(back)) = (side(line.front), side(line.back))
            else {
                continue;
            };
            for (near, far) in [(front, back), (back, front)] {
                let (Some(here), Some(step)) =
                    (sectors.get(near.sector), sectors.get(far.sector))
                else {
                    continue;
                };
                if near.sector == far.sector {
                    continue;
                }
                let moves = moving.contains(&far.sector);
                if near.lower.is_none()
                    && (moves || step.floor_height > here.floor_height)
                    && let Some(open) = floors.get_mut(far.sector)
                {
                    open.insert(near.sector);
                }
                let under_sky = step
                    .ceiling_flat
                    .is_some_and(|flat| flat.as_str() == SKY_FLAT);
                if near.upper.is_none()
                    && !under_sky
                    && (moves || step.ceiling_height < here.ceiling_height)
                    && let Some(open) = ceilings.get_mut(far.sector)
                {
                    open.insert(near.sector);
                }
            }
        }
        Self { floors, ceilings }
    }

    /// What shows below `step`'s floor and above its ceiling.
    pub(super) fn shown_past(
        &self,
        step: usize,
    ) -> impl Iterator<Item = ShownPlanes> {
        let shown = move |planes: &[BTreeSet<usize>], floor| {
            let open = planes.get(step).cloned().unwrap_or_default();
            open.into_iter().map(move |sector| ShownPlanes {
                sector,
                floor,
                ceiling: !floor,
                step: Some(step),
            })
        };
        shown(&self.floors, true).chain(shown(&self.ceilings, false))
    }
}

#[cfg(test)]
mod tests {
    use redlink_resources::LumpName;

    use super::*;

    const fn side(sector: usize) -> MapSidedef {
        MapSidedef {
            x_offset: 0,
            y_offset: 0,
            upper: None,
            lower: None,
            middle: None,
            sector,
        }
    }

    fn sector(ceiling_height: i32, ceiling_flat: &str) -> MapSector {
        MapSector {
            floor_height: 0,
            ceiling_height,
            floor_flat: None,
            ceiling_flat: LumpName::parse(ceiling_flat).ok(),
            light_level: 160,
            special: 0,
            tag: 0,
        }
    }

    #[test]
    fn nothing_shows_above_a_sky() {
        let line = MapLinedef {
            start: 0,
            end: 1,
            flags: 0,
            special: 0,
            tag: 0,
            front: Some(0),
            back: Some(1),
        };
        let shown = |flat| {
            let sectors = [sector(192, "CEILING"), sector(160, flat)];
            let moving = BTreeSet::from([1]);
            OpenSteps::new(&[line], &[side(0), side(1)], &sectors, &moving)
                .shown_past(1)
                .filter(|shown| shown.ceiling)
                .count()
        };

        assert_eq!(shown("CEILING"), 1);
        assert_eq!(shown(SKY_FLAT), 0);
    }
}
