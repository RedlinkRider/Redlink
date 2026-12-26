//! Floors and ceilings that borrow the light of another sector.
//!
//! Boom's lines 213 and 261 light the floor or ceiling of the sectors with
//! their tag by the sector in front of the line. Source: `floorlightsec` and
//! `ceilinglightsec`, set in `P_SpawnSpecials`; only the facts are used.

use std::collections::BTreeMap;

use super::{RuntimeLevel, RuntimeLine, RuntimeSector, RuntimeSectorId};
use crate::specials::{LineAction, LitPlane};

/// The sectors whose light a sector's floor and ceiling borrow; `None` for a
/// plane in the light of its own. See the [example](RuntimeLevel).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BorrowedLight {
    /// Set by line 213.
    pub floor: Option<RuntimeSectorId>,
    /// Set by line 261.
    pub ceiling: Option<RuntimeSectorId>,
}

/// The light that lines give the sectors with their tag, the last line's if
/// several do.
pub(super) fn borrowed_lights(
    lines: &[RuntimeLine],
    sectors: &[RuntimeSector],
) -> BTreeMap<usize, BorrowedLight> {
    let mut lights = BTreeMap::<usize, BorrowedLight>::new();
    for line in lines {
        let LineAction::TransferLight(plane) = line.special.action else {
            continue;
        };
        for (index, _) in sectors
            .iter()
            .enumerate()
            .filter(|(_, sector)| sector.tag == line.tag)
        {
            let light = lights.entry(index).or_default();
            match plane {
                LitPlane::Floor => light.floor = line.front,
                LitPlane::Ceiling => light.ceiling = line.front,
            }
        }
    }
    lights
}

impl RuntimeLevel {
    /// Every sector with a floor or ceiling in the light of another one, for
    /// as long as the level runs. See the [example](Self).
    pub fn borrowed_lights(
        &self,
    ) -> impl Iterator<Item = (RuntimeSectorId, BorrowedLight)> + '_ {
        self.borrowed_lights.iter().filter_map(|(&index, &light)| {
            Some((self.sector_id(index)?, light))
        })
    }

    /// The light of what stands in `sector`: halfway between those of its
    /// floor and ceiling. `light_of` gives the light that a sector is drawn
    /// in. Source: `R_Subsector` and, for the weapon, MBF's
    /// `R_DrawPlayerSprites`. See the [example](Self).
    pub fn light_on_bodies(
        &self,
        sector: RuntimeSectorId,
        light_of: impl Fn(RuntimeSectorId) -> Option<i32>,
    ) -> Option<i32> {
        let Some(borrowed) = self.borrowed_lights.get(&sector.index()) else {
            return light_of(sector);
        };
        let floor = light_of(borrowed.floor.unwrap_or(sector))?;
        let ceiling = light_of(borrowed.ceiling.unwrap_or(sector))?;
        Some(i32::midpoint(floor, ceiling))
    }
}

#[cfg(test)]
mod tests;
