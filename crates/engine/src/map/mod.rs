//! Runtime interpretation of decoded map geometry.

#[allow(
    dead_code,
    reason = "BSP ordering is introduced before camera visibility consumes it"
)]
mod bsp;
mod geometry;
mod runtime;

pub(crate) use geometry::{
    bsp_cell_polygons, polygon_is_strictly_convex, subsector_polygon,
};

pub use runtime::{
    MapPoint, PlayerStart, RuntimeLevel, RuntimeLine, RuntimeLookupError,
    RuntimeMapError, RuntimeSector, RuntimeSectorId,
};
