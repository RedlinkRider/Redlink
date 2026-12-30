//! Runtime interpretation of decoded map geometry.

mod actor_trace;
mod deep_water;
mod exit;
mod flat_placement;
mod friction;
mod light_transfer;
pub(crate) mod line_trace;
mod load;
mod position;
mod report;
mod runtime;
mod sector_colormap;
mod sky_transfer;
mod teleport;
mod translucent_lines;

pub use actor_trace::{ActorTraceHit, ActorTracePoint, trace_actors};
pub(crate) use actor_trace::{
    hitscan_actors, hitscan_thing_fraction, segment_box_fractions,
    segment_diagonal_fraction,
};
pub use deep_water::colormap_sidedefs;
pub use exit::MapExitRoute;
pub use flat_placement::{PlacedFlat, placed_flats};
pub(crate) use friction::{Friction, body_bounce, full_bounce, player_bounce};
pub use light_transfer::BorrowedLight;
pub use line_trace::{LineCrossing, line_crossings};
pub use load::LevelOptions;
pub(crate) use position::BLOCKING_LINE;
#[cfg(test)]
pub(crate) use position::CONTACT_TOLERANCE;
pub use position::{
    MAX_STEP_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS, PositionCheck,
    PositionQueryInput, PositionQueryResult, check_position, query_position,
};
pub(crate) use position::{
    PositionBlockReason, approx_distance, box_segment_contact,
    overlapping_solid_thing, query_geometry, sector_position,
};
pub(crate) use report::{PULL_POINT, PUSH_POINT};
#[cfg(test)]
pub(crate) use runtime::TWO_SIDED;
pub use runtime::{
    ActorId, ActorSpawnError, ActorState, ActorTarget, DoomPlayerNumber,
    MapPoint, PlayerStart, RestoreError, RuntimeActor, RuntimeActorSpawn,
    RuntimeLevel, RuntimeLine, RuntimeLookupError, RuntimeMapError,
    RuntimeSector, RuntimeSectorId, RuntimeThing, RuntimeThingId, SightBody,
    SkillLevel, SoundEvent, SoundOrigin,
};
pub(crate) use runtime::{
    Balance, CeilingDirection, Definitions, DollHit, LineCandidates,
    LineEffect, MoveDirection, Opening, PlayerHit, SavedLevel, StateTic,
    spawn_angle_degrees,
};
pub use sky_transfer::{SkyTransfer, sky_transfers};
pub(crate) use teleport::SilentArrival;
pub use translucent_lines::translucent_lines;
