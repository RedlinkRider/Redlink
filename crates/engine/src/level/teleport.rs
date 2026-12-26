//! Where Boom's silent teleports take a body.

use std::f64::consts::{FRAC_PI_2, PI};

use super::line_trace::point_on_front_side;
use super::{
    MAX_STEP_HEIGHT, MapPoint, PLAYER_HEIGHT, RuntimeLevel, RuntimeLine,
    check_position, spawn_angle_degrees,
};

/// The most and the size of the nudges that bring a body to the right side of
/// the line it leaves by. Source: `FUDGEFACTOR`.
const NUDGES: u32 = 10;
const NUDGE: f64 = 1.0 / 65536.0;

/// Where a silent teleport takes a body and how far it turns it. The body
/// keeps its height above the floor and its momentum, turned with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SilentArrival {
    pub(crate) position: MapPoint,
    /// The floor the body's height is kept above.
    pub(crate) floor_z: f64,
    pub(crate) turn_radians: f64,
    /// Whether the body goes on where it was going, as through a doorway, so
    /// that its last movement can be drawn there.
    pub(crate) seamless: bool,
}

impl SilentArrival {
    /// `vector` turned with the body.
    pub(crate) fn turned(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (sin, cos) = self.turn_radians.sin_cos();
        [x * cos - y * sin, y * cos + x * sin]
    }

    /// Where the movement to draw begins for a body that came from `start`
    /// to `from`, where it was teleported.
    pub(crate) fn drawn_start(
        &self,
        from: MapPoint,
        start: MapPoint,
    ) -> MapPoint {
        if !self.seamless {
            return self.position;
        }
        let [x, y] = self.turned([start.x - from.x, start.y - from.y]);
        MapPoint { x: self.position.x + x, y: self.position.y + y }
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
        let turn_radians = line.angle_radians() - facing + FRAC_PI_2;
        Some(SilentArrival {
            position: destination.position,
            floor_z: self.sector_at(destination.position)?.floor_height,
            turn_radians,
            seamless: false,
        })
    }

    /// The arrival of a body, `player` if it is the player's own, that crossed
    /// `line` to `from` and leaves by the first other two-sided line with its
    /// tag: by the front of that line, or by its back if `reversed`. Source:
    /// Boom's `EV_SilentLineTeleport`.
    pub(crate) fn silent_line_arrival(
        &self,
        line: usize,
        from: MapPoint,
        reversed: bool,
        player: bool,
    ) -> Option<SilentArrival> {
        let source = self.line(line)?;
        if source.tag == 0 {
            return None;
        }
        let (_, exit) = self.lines().enumerate().find(|&(index, exit)| {
            index != line && exit.tag == source.tag && exit.back.is_some()
        })?;
        let front = self.sector(exit.front?)?.floor_height;
        let back = self.sector(exit.back?)?.floor_height;
        let half_turn = if reversed { 0.0 } else { PI };
        let mut arrival = SilentArrival {
            position: from,
            floor_z: front.max(back),
            turn_radians: half_turn + exit.angle_radians()
                - source.angle_radians(),
            seamless: true,
        };
        arrival.position = Some(beyond(&arrival, source, exit, from, reversed))
            .filter(|&place| player && self.has_room(place, arrival.floor_z))
            .unwrap_or_else(|| {
                let behind = reversed || (player && front < back);
                on_exit_line(source, exit, from, reversed, behind)
            });
        Some(arrival)
    }

    /// Whether the player fits at `position`, stepping there from `floor_z`.
    fn has_room(&self, position: MapPoint, floor_z: f64) -> bool {
        check_position(self, position).is_some_and(|bounds| {
            bounds.fits()
                && bounds.ceiling_z - bounds.floor_z >= PLAYER_HEIGHT
                && bounds.floor_z - floor_z <= MAX_STEP_HEIGHT
        })
    }
}

/// The point `along` a line, from 0 at its start to 1 at its end.
fn point_along(line: &RuntimeLine, along: f64) -> MapPoint {
    MapPoint {
        x: line.start.x + (line.end.x - line.start.x) * along,
        y: line.start.y + (line.end.y - line.start.y) * along,
    }
}

/// As far past the `exit` line as `from` is past the `source` line, which
/// leaves the walk unbroken. As in Helion; Boom puts the body on the line.
fn beyond(
    arrival: &SilentArrival,
    source: &RuntimeLine,
    exit: &RuntimeLine,
    from: MapPoint,
    reversed: bool,
) -> MapPoint {
    let (dx, dy) =
        (source.end.x - source.start.x, source.end.y - source.start.y);
    let along = ((from.x - source.start.x) * dx
        + (from.y - source.start.y) * dy)
        / (dx * dx + dy * dy);
    let left = point_along(source, along);
    let entered = point_along(exit, if reversed { along } else { 1.0 - along });
    let [x, y] = arrival.turned([from.x - left.x, from.y - left.y]);
    MapPoint { x: entered.x + x, y: entered.y + y }
}

/// The place on the `exit` line itself, nudged to the side the body has to be
/// on: `behind` it or in front.
fn on_exit_line(
    source: &RuntimeLine,
    exit: &RuntimeLine,
    from: MapPoint,
    reversed: bool,
    behind: bool,
) -> MapPoint {
    let (dx, dy) =
        (source.end.x - source.start.x, source.end.y - source.start.y);
    let along = if dx.abs() > dy.abs() {
        (from.x - source.start.x) / dx
    } else {
        (from.y - source.start.y) / dy
    };
    let mut point =
        point_along(exit, if reversed { along } else { 1.0 - along });
    let (dx, dy) = (exit.end.x - exit.start.x, exit.end.y - exit.start.y);
    for _ in 0..NUDGES {
        if point_on_front_side(point, exit.start, exit.end) != behind {
            break;
        }
        if dx.abs() > dy.abs() {
            point.y += if (dx < 0.0) == behind { -NUDGE } else { NUDGE };
        } else {
            point.x += if (dy < 0.0) == behind { NUDGE } else { -NUDGE };
        }
    }
    point
}
