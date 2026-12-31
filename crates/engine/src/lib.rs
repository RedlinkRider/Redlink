//! World simulation, player movement and level progression.
//!
//! Start with decoded map data. Keep a single [`World`] across frames so the
//! fractional time and pending actions survive until the next tic.
//!
//! ```
//! use redlink_engine::{PlayerBody, PlayerCommand, PositionQueryInput, RuntimeLevel,
//!                      World, query_position};
//! use redlink_resources::{LoadedMap, ResourceStore};
//!
//! fn start(loaded: &LoadedMap, resources: &ResourceStore)
//!     -> Result<World, Box<dyn std::error::Error>>
//! {
//!     let LoadedMap { data, textures, compat_level, compat_options, definitions, .. } =
//!         loaded;
//!     let profile = RuntimeLevel::start_profile(data, *compat_level)
//!         .with_options(*compat_options);
//!     let level = RuntimeLevel::start(
//!         data,
//!         profile,
//!         definitions,
//!         &|name| textures.side_height(name),
//!         &resources.decode_switch_pairs(profile, textures)?,
//!         Default::default(),
//!         None,
//!     )?;
//!     let player = PlayerBody::spawn(&level)?;
//!     Ok(World::new(level, player))
//! }
//!
//! fn frame(world: &mut World, seconds: f64, command: PlayerCommand) {
//!     let outcome = world.advance(command, false, seconds);
//!     if let Some(exit) = outcome.exit_request {
//!         println!("Requested exit {exit:?}");
//!     }
//!     let player = world.body();
//!     let input = PositionQueryInput::player(player.position(), player.feet_z());
//!     if let Some(result) = query_position(world.level(), input) {
//!         println!("Contacted lines {:?}", result.contacted_lines());
//!     }
//! }
//! ```
//!
//! The other examples play in a small room: `room::map` is its map data,
//! `room::level` a started level and `room::world` a world with a player. Its
//! source is `tests/support/room.rs` in this crate.
//!
//! For callers that already count tics, call [`World::tick`] once per tic.
//! A [`TicCommandBuilder`] retains turn acceleration across successive inputs.
//!
//! ```
//! use redlink_engine::{TicCommandBuilder, TicInput};
//! let mut builder = TicCommandBuilder::default();
//! let command = builder.build(TicInput { forward: true, ..Default::default() });
//! assert!(command.forward_move > 0);
//! ```

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links
)]

// The simulation's modules use only the ones before them: specials, level,
// actors, player, lights, switches, scroll and pushers, movers, activation,
// world. See docs/architecture/crates.md.
mod activation;
mod actors;
mod automap;
mod cheats;
mod clock;
mod compat;
mod finale;
mod intermission;
pub(crate) mod level;
mod lights;
mod movers;
mod player;
mod pushers;
mod random;
mod reached;
mod scroll;
mod specials;
mod switches;
mod things;
mod tic_command;
mod world;

pub use activation::USE_RANGE;
pub use automap::{
    AUTOMAP_MARK_SLOTS, AutomapCheat, AutomapLine, AutomapLineStyle,
    AutomapMarks, AutomapState, AutomapView, AutomapViewInput, crosshair,
    player_arrow, thing_triangles,
};
pub use cheats::{BeholdPower, CheatAction, CheatInput};
pub use clock::SimulationRate;
pub use compat::{
    CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
    compatibility_for_map,
};
pub use finale::{CAST_MAP, CastCall, FinalePage};
pub use intermission::{
    InterlevelFacts, InterlevelPage, Intermission, IntermissionInput,
    IntermissionMap, IntermissionOutcome, IntermissionPage, StatsCount,
};
pub use level::{
    ActorId, ActorSpawnError, ActorState, ActorTarget, ActorTraceHit,
    ActorTracePoint, BorrowedLight, DoomPlayerNumber, LevelOptions,
    LineCrossing, MAX_STEP_HEIGHT, MapExitRoute, MapPoint, PLAYER_HEIGHT,
    PLAYER_RADIUS, PlacedFlat, PlayerStart, PositionCheck, PositionQueryInput,
    PositionQueryResult, RestoreError, RuntimeActor, RuntimeActorSpawn,
    RuntimeLevel, RuntimeLine, RuntimeLookupError, RuntimeMapError,
    RuntimeSector, RuntimeSectorId, RuntimeThing, RuntimeThingId, SightBody,
    SkillLevel, SkyTransfer, SoundEvent, SoundOrigin, check_position,
    colormap_sidedefs, line_crossings, placed_flats, query_position,
    sky_transfers, trace_actors, translucent_lines,
};
pub use movers::{
    DoorPhase, MusicChange, PlatformPhase, SectorMovers, UseOutcome,
    changing_ceiling_surfaces, changing_floor_surfaces, movable_sectors,
    scrolling_surfaces,
};
pub use player::{
    AmmoType, PLAYER_EYE_HEIGHT, PlayerBody, PlayerCommand, PlayerInventory,
    PlayerPowers, PlayerSpawnError, PlayerVector, PlayerWeapon, TintStrength,
    WEAPON_BOTTOM, WEAPON_TOP, WeaponAttack, WeaponType,
};
pub use scroll::ScrolledSurface;
pub use specials::{
    Activation, ActiveDoorUse, CeilingAction, CeilingMove, CeilingTarget,
    CrusherAction, CrusherSound, DeadlyFloor, DoorAction, DoorKind,
    ElevatorTarget, ExitKind, FlatPlacement, FloorAction, FloorTarget,
    KeyColor, KeyItem, KeyLock, LiftAction, LiftTarget, LightAction,
    LightEffect, LineAction, LineActivator, LineSpecial, LitPlane, PlacedFlats,
    PlaneDirection, PlatformAction, PushAction, ScrollAction, ScrollDrive,
    ScrollEffect, SectorDamage, SectorSpecial, SectorTarget, SongChange,
    SpecialChange, StairAction, SuitProtection, SurfaceChange, SurfaceModel,
    TeleportAction, TimedDoor, Trigger, decode_line_special,
    decode_sector_special,
};
pub use things::{DoomPickupKind, doom_pickup_kind};
pub use tic_command::{TicCommand, TicCommandBuilder, TicInput};
pub use world::{SavedWorld, TicOutcome, World};
