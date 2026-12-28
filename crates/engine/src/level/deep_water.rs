//! Sectors with a second floor and ceiling inside them.
//!
//! Boom's line 242 gives the sectors with its tag those of the sector in front
//! of it, its control sector. A lake uses the floor as its surface, so what
//! lies below is under water. Source: `heightsec`, set in `P_SpawnSpecials`;
//! only the facts are used.

use std::collections::BTreeMap;

use super::{
    RuntimeLevel, RuntimeLine, RuntimeSector, RuntimeSectorId, SightBody,
};
use crate::specials::LineAction;

/// The control sector of every sector with deep water, the last line's if
/// several give it one.
pub(super) fn water_controls(
    lines: &[RuntimeLine],
    sectors: &[RuntimeSector],
) -> BTreeMap<usize, RuntimeSectorId> {
    let mut controls = BTreeMap::new();
    for line in lines {
        if line.special.action == LineAction::TransferHeights
            && let Some(control) = line.front
        {
            let tagged = sectors
                .iter()
                .enumerate()
                .filter(|(_, sector)| sector.tag == line.tag);
            controls.extend(tagged.map(|(index, _)| (index, control)));
        }
    }
    controls
}

/// The sidedef whose textures name the colormaps of each control sector, for
/// a view from its deep water: above, inside and below it by the upper, middle
/// and lower one. Of several, the map's last sidedef counts. Source:
/// `P_LoadSideDefs2`.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::colormap_sidedefs;
///
/// assert!(colormap_sidedefs(&room::level()?).is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn colormap_sidedefs(
    level: &RuntimeLevel,
) -> BTreeMap<RuntimeSectorId, usize> {
    let mut sidedefs = BTreeMap::new();
    for line in level.lines() {
        if line.special.action == LineAction::TransferHeights
            && let (Some(control), Some(sidedef)) =
                (line.front, line.front_sidedef)
        {
            let last = sidedefs.entry(control).or_insert(sidedef);
            *last = sidedef.max(*last);
        }
    }
    sidedefs
}

impl RuntimeLevel {
    /// Every sector with deep water, and its control sector.
    /// See the [example](Self).
    pub fn deep_water(
        &self,
    ) -> impl Iterator<Item = (RuntimeSectorId, RuntimeSectorId)> + '_ {
        self.water_controls.iter().filter_map(|(&index, &control)| {
            Some((self.sector_id(index)?, control))
        })
    }

    /// The control sector of `sector`, if Boom's line 242 gives it deep water:
    /// the one whose floor is the surface. See the [example](Self).
    #[must_use]
    pub fn control_sector(
        &self,
        sector: RuntimeSectorId,
    ) -> Option<RuntimeSectorId> {
        self.water_controls.get(&sector.index()).copied()
    }

    /// The planes of the deep water in `sector` as they are now, if any.
    pub(crate) fn water_control(
        &self,
        sector: RuntimeSectorId,
    ) -> Option<&RuntimeSector> {
        self.sector(self.control_sector(sector)?)
    }

    /// Whether the planes of the water in `sector` hide `inside`, which
    /// stands there, and `other` from each other: `inside` is below the
    /// surface and `other` above it, or `inside` is above the upper plane and
    /// `other` below it. A body above the surface looks down freely. Source:
    /// `P_CheckSight`.
    ///
    /// Boom takes the height of the wrong body where it compares with the
    /// ceiling. Each body has its own here, as in Helion.
    pub(super) fn water_parts(
        &self,
        sector: RuntimeSectorId,
        inside: SightBody,
        other: SightBody,
    ) -> bool {
        let Some(water) = self.water_control(sector) else {
            return false;
        };
        let (floor, ceiling) = (water.floor_height, water.ceiling_height);
        let parted = |low: SightBody, high: SightBody, plane: f64| {
            low.feet_z + low.height <= plane && high.feet_z >= plane
        };
        parted(inside, other, floor) || parted(other, inside, ceiling)
    }
}

#[cfg(test)]
mod tests;
