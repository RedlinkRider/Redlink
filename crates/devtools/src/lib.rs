//! Redlink's developer tools: reports and measurements that check the
//! libraries headlessly, through their public APIs only.

#![forbid(unsafe_code)]

mod actor_sim;
mod command;
pub mod frame_stats;
#[cfg(not(target_arch = "wasm32"))]
mod geometry_audit;
mod level;
mod reports;
#[cfg(not(target_arch = "wasm32"))]
mod snapshot;
#[cfg(not(target_arch = "wasm32"))]
mod snapshot_compare;
#[cfg(not(target_arch = "wasm32"))]
mod specials;
mod steps;
#[cfg(not(target_arch = "wasm32"))]
mod view_coverage;
mod viewpoint;
mod world_sim;

use std::io;

use redlink_engine::{PlayerSpawnError, RuntimeMapError};
use redlink_render::RenderError;
use redlink_render::mesh::SceneError;
use redlink_resources::ResourceError;
use thiserror::Error;

pub use crate::actor_sim::{ActorSimRun, missiles_in_flight};
pub use crate::command::DevCommand;
#[cfg(not(target_arch = "wasm32"))]
pub use crate::geometry_audit::write_geometry_audit;
pub use crate::level::{
    LoadedLevel, start_level, write_actor_sim_report,
    write_map_geometry_report, write_world_sim_report,
};
pub use crate::reports::{write_gpu_report, write_resource_report};
#[cfg(not(target_arch = "wasm32"))]
pub use crate::snapshot::{SnapshotView, render_snapshot, write_png};
#[cfg(not(target_arch = "wasm32"))]
pub use crate::snapshot_compare::compare_png;
#[cfg(not(target_arch = "wasm32"))]
pub use crate::specials::write_specials_report;
pub use crate::steps::{SnapshotStep, SnapshotSteps};
#[cfg(not(target_arch = "wasm32"))]
pub use crate::view_coverage::{ViewCoverageRun, write_view_coverage_report};
pub use crate::viewpoint::{SnapshotSize, ViewPoint, ViewPointError};
pub use crate::world_sim::WorldSimRun;

#[derive(Debug, Error)]
pub enum DevToolError {
    #[error("could not write the report: {0}")]
    Output(#[from] io::Error),
    #[error(transparent)]
    Resource(#[from] ResourceError),
    #[error(transparent)]
    RuntimeMap(#[from] RuntimeMapError),
    #[error(transparent)]
    Scene(#[from] SceneError),
    #[error(transparent)]
    ScenePreparation(#[from] redlink_scene::ScenePreparationError),
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Png(#[from] png::EncodingError),
    #[error("the view point is outside every sector; give its height as X,Y,Z")]
    OutsideMap,
    #[error("could not spawn player one: {0}")]
    PlayerSpawn(#[source] PlayerSpawnError),
    #[error("player one does not fit at {0},{1}")]
    PlayerDoesNotFit(f64, f64),
    #[error("the mounted IWAD is unavailable in the resource store")]
    MountedIwadUnavailable,
    #[error("resource metadata is unavailable for directory entry {0}")]
    ResourceMetadataUnavailable(usize),
    #[error(
        "{unexplained} missing surfaces are unexplained, and {failed_maps} maps \
         could not be loaded"
    )]
    GeometryAudit { unexplained: usize, failed_maps: usize },
    #[error("could not decode baseline PNG: {0}")]
    PngDecode(#[from] png::DecodingError),
    #[error("unsupported baseline PNG format")]
    BaselineFormat,
    #[error("snapshot dimensions {actual:?} differ from baseline {expected:?}")]
    SnapshotDimensions { expected: (u32, u32), actual: (u32, u32) },
    #[error("{0} pixels differ from the baseline snapshot")]
    SnapshotPixels(usize),
}

#[cfg(test)]
mod tests;
