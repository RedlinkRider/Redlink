//! Runtime interpretation of decoded map geometry.

#[allow(
    dead_code,
    reason = "BSP ordering is introduced before camera visibility consumes it"
)]
mod bsp;
mod geometry;

pub(crate) use geometry::{
    bsp_cell_polygons, polygon_is_strictly_convex, subsector_polygon,
};
