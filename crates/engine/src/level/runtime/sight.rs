//! Classic line of sight between actors and players.

use super::{MapPoint, RuntimeLevel};
use crate::level::line_trace;

/// A body that looks or is looked at: feet position and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightBody {
    pub position: MapPoint,
    pub feet_z: f64,
    pub height: f64,
}

impl RuntimeLevel {
    /// Whether `looker` can see any part of `target`, as classic Doom's
    /// `P_CheckSight` decides: the map's REJECT table first, then a trace
    /// from the looker's eye, three quarters up its height, that every
    /// crossed line's opening narrows.
    #[must_use]
    pub fn check_sight(&self, looker: SightBody, target: SightBody) -> bool {
        if self.rejected(looker.position, target.position) {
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
    pub(crate) fn slope_window(
        &self,
        from: MapPoint,
        z: f64,
        to: MapPoint,
        (mut bottom_slope, mut top_slope): (f64, f64),
    ) -> Option<(f64, f64)> {
        for crossing in line_trace::line_crossings(self, from, to) {
            let Some(line) = self.line(crossing.line) else { continue };
            let (Some(front), Some(back)) = (
                line.front.and_then(|id| self.sector(id)),
                line.back.and_then(|id| self.sector(id)),
            ) else {
                return None;
            };
            if !line.has_two_sided_flag() {
                return None;
            }
            let same_floor = front.floor_height == back.floor_height;
            let same_ceiling = front.ceiling_height == back.ceiling_height;
            if same_floor && same_ceiling {
                continue;
            }
            let open_top = front.ceiling_height.min(back.ceiling_height);
            let open_bottom = front.floor_height.max(back.floor_height);
            if open_bottom >= open_top {
                return None;
            }
            let Some(fraction) =
                line_trace::trace_fraction(from, to, line.start, line.end)
                    .filter(|fraction| *fraction > 0.0)
            else {
                continue;
            };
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

    /// Whether the REJECT table marks the two points' sectors as never
    /// seeing each other. A missing or short table rejects nothing.
    fn rejected(&self, from: MapPoint, to: MapPoint) -> bool {
        let (Ok(from), Ok(to)) =
            (self.point_sector(from), self.point_sector(to))
        else {
            return false;
        };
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
