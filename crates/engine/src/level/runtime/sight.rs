//! Classic line of sight between actors and players.

use super::{MapPoint, Opening, RuntimeLevel, RuntimeSectorId};
use crate::level::line_trace;

/// A body that looks or is looked at: feet position and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightBody {
    /// Horizontal position of the body tested for line of sight.
    pub position: MapPoint,
    /// Absolute height of the feet in map units.
    pub feet_z: f64,
    /// Body height in map units, used to determine its visible vertical interval.
    pub height: f64,
}

impl RuntimeLevel {
    /// Whether `looker` can see any part of `target`, as classic Doom's
    /// `P_CheckSight` decides: the map's REJECT table first, then the surface
    /// of Boom's deep water between them, then a trace from the looker's eye, three quarters up its height, that every
    /// crossed line's opening narrows.
    ///
    /// ```
    /// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
    /// use redlink_engine::{MapPoint, SightBody};
    ///
    /// let level = room::level()?;
    /// let at = |x| SightBody { position: MapPoint { x, y: 0.0 }, feet_z: 0.0, height: 56.0 };
    /// assert!(level.check_sight(at(-96.0), at(0.0)));
    /// // The closed door is in the way.
    /// assert!(!level.check_sight(at(0.0), at(160.0)));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn check_sight(&self, looker: SightBody, target: SightBody) -> bool {
        if let (Ok(from), Ok(to)) = (
            self.point_sector(looker.position),
            self.point_sector(target.position),
        ) && (self.rejected(from, to)
            || self.water_parts(from, looker, target)
            || self.water_parts(to, looker, target))
        {
            return false;
        }
        let eye = looker.feet_z + looker.height * 0.75;
        self.slope_window(
            looker.position,
            eye,
            target.position,
            (target.feet_z - eye, target.feet_z + target.height - eye),
        )
        .is_some()
    }

    /// Narrows `(bottom, top)`, a window of slopes from height `z` at `from`
    /// toward `to`, by the opening of every line the trace crosses, as
    /// classic sight and aiming traces do. Slopes are height changes over
    /// the whole trace. `None` means a line blocks or the window closed.
    /// Narrowing takes a maximum and a minimum, so crossing order is free.
    pub(crate) fn slope_window(
        &self,
        from: MapPoint,
        z: f64,
        to: MapPoint,
        (mut bottom_slope, mut top_slope): (f64, f64),
    ) -> Option<(f64, f64)> {
        for (index, fraction) in line_trace::unordered_crossings(self, from, to)
        {
            let Some(line) = self.line(index) else { continue };
            let (front, back) = self.line_sectors(line)?;
            if !line.has_two_sided_flag() {
                return None;
            }
            let same_floor = front.floor_height == back.floor_height;
            let same_ceiling = front.ceiling_height == back.ceiling_height;
            if same_floor && same_ceiling {
                continue;
            }
            let Opening { floor: open_bottom, ceiling: open_top } =
                front.opening_with(back);
            if open_bottom >= open_top {
                return None;
            }
            if fraction <= 0.0 {
                continue;
            }
            if !same_floor {
                bottom_slope = bottom_slope.max((open_bottom - z) / fraction);
            }
            if !same_ceiling {
                top_slope = top_slope.min((open_top - z) / fraction);
            }
            if top_slope <= bottom_slope {
                return None;
            }
        }
        Some((bottom_slope, top_slope))
    }

    /// Whether the REJECT table marks the two sectors as never seeing each
    /// other. A missing or short table rejects nothing.
    fn rejected(&self, from: RuntimeSectorId, to: RuntimeSectorId) -> bool {
        let Some(pair) = from
            .index()
            .checked_mul(self.sectors.len())
            .and_then(|row| row.checked_add(to.index()))
        else {
            return false;
        };
        self.reject
            .get(pair / 8)
            .is_some_and(|byte| byte & (1 << (pair % 8)) != 0)
    }
}

#[cfg(test)]
mod tests;
