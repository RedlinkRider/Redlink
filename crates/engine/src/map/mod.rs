//! Runtime interpretation of decoded map geometry.

#[allow(
    dead_code,
    reason = "BSP ordering is introduced before camera visibility consumes it"
)]
mod bsp;
mod geometry;
mod runtime;

use redlink_resources::{DecodedMap, MapThing};

const PLAYER_ONE_START: u16 = 1;

/// Returns the map thing the player-one body and view start from.
///
/// Classic Doom spawns a player body at every player-one start in thing
/// order and leaves control with the last one; earlier bodies stay behind
/// as inert duplicates that maps use for scripted effects. The last start
/// is therefore the real one.
pub(crate) fn player_one_start(map: &DecodedMap) -> Option<MapThing> {
    map.things().filter(|thing| thing.type_id == PLAYER_ONE_START).last()
}

pub(crate) use geometry::{
    bsp_cell_polygons, polygon_is_strictly_convex, subsector_polygon,
};

pub use runtime::{
    MapPoint, PlayerStart, RuntimeLevel, RuntimeLine, RuntimeLookupError,
    RuntimeMapError, RuntimeSector, RuntimeSectorId,
};
