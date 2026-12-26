//! Sectors with a sky of their own.
//!
//! MBF's lines 271 and 272 give the sectors with their tag the upper texture
//! of their front side as sky. Source: `sector_t::sky`, set in
//! `P_SpawnSpecials`; only the facts are used.

use std::collections::BTreeMap;

use super::{RuntimeLevel, RuntimeSectorId};
use crate::specials::LineAction;

/// Where a sector's own sky comes from. See the [example](sky_transfers).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SkyTransfer {
    /// The sidedef whose upper texture is the sky. Its offsets and scrolling
    /// move the sky.
    pub sidedef: usize,
    /// Whether the texture appears mirrored, as Doom's own sky does.
    pub mirrored: bool,
}

/// The sky that lines give the sectors with their tag, the last line's if
/// several do. The other sectors have the map's.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::sky_transfers;
///
/// assert!(sky_transfers(&room::level()?).is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn sky_transfers(
    level: &RuntimeLevel,
) -> BTreeMap<RuntimeSectorId, SkyTransfer> {
    let mut skies = BTreeMap::new();
    for line in level.lines() {
        if let LineAction::TransferSky { mirrored } = line.special.action
            && let Some(sidedef) = line.front_sidedef
        {
            let sky = SkyTransfer { sidedef, mirrored };
            let tagged = level.sectors_with_tag(line.tag);
            skies.extend(tagged.map(|sector| (sector, sky)));
        }
    }
    skies
}

#[cfg(test)]
mod tests;
