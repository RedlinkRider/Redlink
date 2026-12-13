//! Runtime interpretation of decoded map geometry.

#[allow(
    dead_code,
    reason = "BSP ordering is introduced before camera visibility consumes it"
)]
mod bsp;
mod exit;
pub(crate) mod line_trace;
mod load;
mod runtime;

pub use exit::MapExitRoute;
pub use line_trace::{LineCrossing, line_crossings};
pub use load::{LevelLoadError, LevelOptions, LoadedLevel};
pub(crate) use runtime::StateTic;
pub use runtime::{
    ActorId, ActorSpawnError, ActorState, ActorTarget, DoomPlayerNumber,
    LineCandidates, LineCandidatesIter, MapPoint, PlayerStart, RuntimeActor,
    RuntimeActorSpawn, RuntimeLevel, RuntimeLine, RuntimeLookupError,
    RuntimeMapError, RuntimeSector, RuntimeSectorId, RuntimeThing,
    RuntimeThingId, SightBody, SkillLevel,
};
