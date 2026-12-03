//! Core game and simulation logic for Redlink.

#![forbid(unsafe_code)]

mod automap;
mod compat;
pub(crate) mod level;
mod player;
mod scene;
mod specials;

pub use automap::{
    AUTOMAP_MARK_SLOTS, AutomapCheat, AutomapLine, AutomapLineStyle,
    AutomapMarks, AutomapState, AutomapView, AutomapViewInput, player_arrow,
};
pub use compat::{CompatLevel, CompatibilityProfile, GameFamily};
pub use level::{
    MapPoint, PlayerStart, RuntimeLevel, RuntimeLine, RuntimeLookupError,
    RuntimeMapError, RuntimeSector, RuntimeSectorId,
};
pub use player::{
    MAX_STEP_HEIGHT, PLAYER_EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS,
    PlayerBody, PlayerCommand, PlayerSpawnError, PlayerVector,
    PositionBlockReason, PositionCheck, check_position,
};
pub use specials::{
    ActionFamily, Activation, ActiveDoorUse, DoorAction, DoorKind, KeyColor,
    KeyItem, KeyLock, LightEffect, LineAction, LineSpecial, SectorDamage,
    SectorSpecial, SectorTarget, SuitProtection, TimedDoor, Trigger,
    decode_line_special, decode_sector_special,
};
pub use specials::{
    DoorPhase, SectorMovers, SimulationRate, USE_RANGE, UseOutcome,
    movable_sectors,
};

pub use scene::{
    AnimatedRange, Camera, CameraInput, HeightLimit, MapScene, MaskedEdge,
    NoclipController, PlaneKind, SceneAnimation, SceneBatch, SceneCluster,
    SceneDiagnostics, SceneError, SceneMaterial, SceneMaterialKind, ScenePlane,
    SceneSwitch, SceneVertex, SurfaceKind, SurfaceOwner, TextureAnchor,
    TextureRules, VertexHeight, VertexLight, build_map_scene,
};
