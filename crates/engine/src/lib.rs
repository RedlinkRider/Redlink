//! Core game and simulation logic for Redlink.

#![forbid(unsafe_code)]

mod scene;

pub use scene::{Camera, MapScene, SceneError, SceneVertex, build_map_scene};
