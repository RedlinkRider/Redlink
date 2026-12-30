//! Floors and ceilings whose flat lies shifted or turned.
//!
//! ID24's lines 2048 to 2056 shift the flats of the sectors with their tag by
//! the line and turn them by its angle, both seen from the map's origin.
//! Source: the ID24 specification; where it is silent, as in Helion.

use std::collections::BTreeMap;

use super::{RuntimeLevel, RuntimeSectorId};
use crate::specials::{FlatPlacement, LineAction, PlacedFlats};

/// How the flat of a floor or ceiling lies. The default is as Doom lays every
/// flat. See the [example](placed_flats).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlacedFlat {
    /// Texels to add to the texture coordinates, which grow to the east and
    /// south, before the turn. Scrolling adds to them.
    pub offset: [f64; 2],
    /// The angle in radians by which the flat is turned counterclockwise about
    /// the map's origin.
    pub angle: f64,
}

/// The floor and ceiling flats of the sectors where a line shifts or turns
/// either. Several lines add up.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{PlacedFlat, placed_flats};
///
/// assert!(placed_flats(&room::level()?).is_empty());
/// assert_eq!(PlacedFlat::default(), PlacedFlat { offset: [0.0; 2], angle: 0.0 });
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn placed_flats(
    level: &RuntimeLevel,
) -> BTreeMap<RuntimeSectorId, [PlacedFlat; 2]> {
    let mut placed = BTreeMap::new();
    for line in level.lines() {
        let LineAction::PlaceFlats(flats, placement) = line.special.action
        else {
            continue;
        };
        let along = [line.end.x - line.start.x, line.end.y - line.start.y];
        let shifts = placement != FlatPlacement::Turn;
        let turns = placement != FlatPlacement::Shift;
        for sector in level.tagged_sectors(line.tag) {
            let [floor, ceiling]: &mut [PlacedFlat; 2] =
                placed.entry(sector).or_default();
            for (flat, other) in
                [(floor, PlacedFlats::Ceiling), (ceiling, PlacedFlats::Floor)]
            {
                if flats == other {
                    continue;
                }
                if shifts {
                    flat.offset[0] -= along[0];
                    flat.offset[1] += along[1];
                }
                if turns {
                    flat.angle += along[1].atan2(along[0]);
                }
            }
        }
    }
    placed
}

#[cfg(test)]
mod tests;
