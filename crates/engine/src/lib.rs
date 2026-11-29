//! Core game and simulation logic for Redlink.

#![forbid(unsafe_code)]

pub(crate) mod map;
mod player;
mod scene;

pub use map::{
    MapPoint, PlayerStart, RuntimeLevel, RuntimeLine, RuntimeLookupError,
    RuntimeMapError, RuntimeSector, RuntimeSectorId,
};
pub use player::{
    MAX_STEP_HEIGHT, PLAYER_EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS,
    PlayerBody, PlayerCommand, PlayerSpawnError, PlayerVector,
    PositionBlockReason, PositionCheck, check_position,
};

pub use scene::{
    Camera, CameraInput, MapScene, NoclipController, SceneBatch,
    SceneDiagnostics, SceneError, SceneMaterial, SceneMaterialKind,
    SceneVertex, build_map_scene,
};
