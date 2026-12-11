//! Redlink's developer tools: reports and measurements that check the
//! libraries headlessly, through their public APIs only.

#![forbid(unsafe_code)]

mod actor_sim;
mod command;
pub mod frame_stats;
mod level;
mod reports;

use std::io;

use redlink_engine::{LevelLoadError, PlayerSpawnError};
use redlink_render::mesh::SceneError;
use redlink_resources::ResourceError;
use thiserror::Error;

pub use crate::command::DevCommand;
pub use crate::level::{write_actor_sim_report, write_map_geometry_report};
pub use crate::reports::{write_gpu_report, write_resource_report};

#[derive(Debug, Error)]
pub enum DevToolError {
    #[error("could not write the report: {0}")]
    Output(#[from] io::Error),
    #[error(transparent)]
    Resource(#[from] ResourceError),
    #[error(transparent)]
    LevelLoad(#[from] LevelLoadError),
    #[error(transparent)]
    Scene(#[from] SceneError),
    #[error("player-one start is not usable: {0:?}")]
    PlayerSpawn(PlayerSpawnError),
    #[error("the mounted IWAD is unavailable in the resource store")]
    MountedIwadUnavailable,
    #[error("resource metadata is unavailable for directory entry {0}")]
    ResourceMetadataUnavailable(usize),
}

#[cfg(test)]
mod tests;
