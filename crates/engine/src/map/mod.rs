//! Runtime interpretation of decoded map geometry.

#[allow(
    dead_code,
    reason = "BSP ordering is introduced before camera visibility consumes it"
)]
mod bsp;
mod geometry;

pub(crate) use geometry::subsector_polygon;
