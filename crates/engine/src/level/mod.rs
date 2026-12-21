//! Runtime interpretation of decoded map geometry.

mod exit;
pub(crate) mod line_trace;
mod load;
mod report;
mod runtime;

pub use exit::MapExitRoute;
pub use line_trace::{LineCrossing, line_crossings};
pub use load::LevelOptions;
pub use runtime::{
    ActorId, ActorSpawnError, ActorState, ActorTarget, DoomPlayerNumber,
    MapPoint, PlayerStart, RuntimeActor, RuntimeActorSpawn, RuntimeLevel,
    RuntimeLine, RuntimeLookupError, RuntimeMapError, RuntimeSector,
    RuntimeSectorId, RuntimeThing, RuntimeThingId, SightBody, SkillLevel,
    SoundEvent, SoundOrigin,
};
pub(crate) use runtime::{LineCandidates, Opening, StateTic};
