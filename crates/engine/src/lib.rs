//! Core game and simulation logic for Redlink.

#![forbid(unsafe_code)]

mod scene;

pub use scene::{
    Camera, CameraInput, MapScene, NoclipController, SceneBatch, SceneError,
    SceneMaterial, SceneVertex, build_map_scene,
};
