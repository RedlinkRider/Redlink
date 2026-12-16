//! Core game and simulation logic for Redlink.

#![forbid(unsafe_code)]

mod automap;
mod cheats;
mod compat;
mod finale;
mod intermission;
pub(crate) mod level;
mod player;
mod random;
mod simulation;
mod specials;
mod things;
mod tic_command;
mod world;

pub use automap::{
    AUTOMAP_MARK_SLOTS, AutomapCheat, AutomapLine, AutomapLineStyle,
    AutomapMarks, AutomapState, AutomapView, AutomapViewInput, crosshair,
    player_arrow, thing_triangles,
};
pub use cheats::{BeholdPower, CheatAction, CheatInput};
pub use compat::{
    CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
    compatibility_for_map,
};
pub use finale::{BUNNY_MAP, CAST_MAP, CastCall, FinalePage};
pub use intermission::{
    Intermission, IntermissionInput, IntermissionMap, IntermissionOutcome,
    IntermissionPage, StatsCount,
};
pub use level::{
    ActorId, ActorSpawnError, ActorState, ActorTarget, DoomPlayerNumber,
    LevelOptions, LineCandidates, LineCandidatesIter, LineCrossing,
    MapExitRoute, MapPoint, PlayerStart, RuntimeActor, RuntimeActorSpawn,
    RuntimeLevel, RuntimeLine, RuntimeLookupError, RuntimeMapError,
    RuntimeSector, RuntimeSectorId, RuntimeThing, RuntimeThingId, SightBody,
    SkillLevel, line_crossings,
};
pub use player::{
    ActorTraceHit, ActorTracePoint, AmmoType, MAX_STEP_HEIGHT,
    PLAYER_EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS, PlayerBody, PlayerCommand,
    PlayerInventory, PlayerPowers, PlayerSpawnError, PlayerVector,
    PlayerWeapon, PositionBlockReason, PositionCheck, PositionQueryInput,
    PositionQueryResult, TintStrength, WEAPON_BOTTOM, WEAPON_TOP, WeaponAttack,
    WeaponType, check_position, query_position, trace_actors,
};
pub use simulation::PlayerStepOutcome;
pub(crate) use simulation::step_player;
pub use specials::{
    ActionFamily, Activation, ActiveDoorUse, CeilingAction, DoorAction,
    DoorKind, ExitKind, FloorAction, KeyColor, KeyItem, KeyLock, LightAction,
    LightEffect, LineAction, LineActivator, LineSpecial, PlatformAction,
    PlatformPhase, SectorDamage, SectorSpecial, SectorTarget, StairAction,
    SuitProtection, TimedDoor, Trigger, decode_line_special,
    decode_sector_special,
};
pub use specials::{
    DoorPhase, SectorMovers, SimulationRate, USE_RANGE, UseOutcome,
    changing_floor_surfaces, movable_sectors, scrolling_sides,
};
pub use things::{
    DoomMonsterDefinition, DoomPickupKind, DoomThingAppearance, DoomThingFrame,
    DoomThingKind, DoomThingSpawnHeight, doom_monster_definition,
    doom_pickup_kind, doom_thing_appearance,
};
pub use tic_command::{TicCommand, TicCommandBuilder, TicInput};
pub use world::World;
