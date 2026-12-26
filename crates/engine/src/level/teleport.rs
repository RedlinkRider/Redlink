//! Where Boom's silent teleports take a body.

use super::{MapPoint, RuntimeLevel, spawn_angle_degrees};

/// Where a silent teleport takes a body and how far it turns it. The body
/// keeps its height above the floor and its momentum, turned with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SilentArrival {
    pub(crate) position: MapPoint,
    /// The floor the body's height is kept above.
    pub(crate) floor_z: f64,
    pub(crate) turn_radians: f64,
}

impl SilentArrival {
    /// `vector` turned with the body.
    pub(crate) fn turned(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (sin, cos) = self.turn_radians.sin_cos();
        [x * cos - y * sin, y * cos + x * sin]
    }
}

impl RuntimeLevel {
    /// The arrival of a body that `line` teleports silently to the teleport
    /// destination its tag selects. Source: Boom's `EV_SilentTeleport`.
    pub(crate) fn silent_arrival(&self, line: usize) -> Option<SilentArrival> {
        let line = self.line(line)?;
        let destination = self.teleport_destination(line.tag)?;
        let facing = f64::from(spawn_angle_degrees(destination.angle_degrees))
            .to_radians();
        // QUIRK: a body walking straight over the line comes out facing as the
        // destination does only when the destination faces square to the line.
        // At other angles `EV_SilentTeleport` turns it the opposite way.
        let turn_radians =
            line.angle_radians() - facing + std::f64::consts::FRAC_PI_2;
        Some(SilentArrival {
            position: destination.position,
            floor_z: self.sector_at(destination.position)?.floor_height,
            turn_radians,
        })
    }
}
