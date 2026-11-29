//! Core game and simulation logic for Redlink.

#![forbid(unsafe_code)]

mod map;
mod scene;

pub use scene::{
    Camera, CameraInput, MapScene, NoclipController, SceneBatch,
    SceneDiagnostics, SceneError, SceneMaterial, SceneMaterialKind,
    SceneVertex, build_map_scene,
};
