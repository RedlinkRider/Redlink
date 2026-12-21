//! Camera coordinates for the renderer.

use crate::RenderError;

/// An eye position and unit viewing direction in renderer coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPose {
    /// Camera position in renderer world coordinates.
    pub position: [f32; 3],
    /// Camera forward direction in renderer world coordinates.
    pub forward: [f32; 3],
}

impl CameraPose {
    /// Converts Doom map coordinates and absolute eye height to a renderer
    /// camera. Yaw turns counterclockwise from east and positive pitch looks
    /// up, both in radians. See the [example](crate).
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::InvalidCamera`] if the converted coordinates
    /// or direction cannot be represented as finite `f32` values.
    pub fn from_map(
        map_x: f64,
        map_y: f64,
        eye_height: f64,
        yaw_radians: f64,
        pitch_radians: f64,
    ) -> Result<Self, RenderError> {
        let horizontal = pitch_radians.cos();
        Ok(Self {
            position: [
                render_f32(map_x)?,
                render_f32(eye_height)?,
                render_f32(-map_y)?,
            ],
            forward: [
                render_f32(yaw_radians.cos() * horizontal)?,
                render_f32(pitch_radians.sin())?,
                render_f32(-yaw_radians.sin() * horizontal)?,
            ],
        })
    }
}

fn render_f32(value: f64) -> Result<f32, RenderError> {
    if value.is_finite() && value.abs() <= f64::from(f32::MAX) {
        Ok(value as f32)
    } else {
        Err(RenderError::InvalidCamera)
    }
}
