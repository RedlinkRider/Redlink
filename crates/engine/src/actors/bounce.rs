//! Bouncing of things with MBF's `BOUNCES` flag, such as grenades. Source:
//! `P_ZMovement` and `P_XYMovement` in MBF.

use super::momentum::wrapped_height;
use crate::level::{
    MapPoint, RuntimeActor, RuntimeLevel, body_bounce, full_bounce,
    player_bounce,
};
use redlink_definitions::actors::ActorFlags;

/// The part of its speed a bouncer under gravity keeps at the floor.
const KEPT: f64 = 0.45;
/// The same for one that floats.
const KEPT_BY_FLOATERS: f64 = 0.70;
/// The same for one that floats and may drop off ledges.
const KEPT_BY_DROPPING_FLOATERS: f64 = 0.85;
/// Fall per tic that gravity adds for each unit of mass. Source:
/// `GRAVITY/256`.
const FALL_PER_MASS: f64 = 1.0 / 256.0;
/// Tics of its fall below which a bouncer stays on the floor.
const RESTING_TICS: f64 = 4.0;

/// A body with `BOUNCES`. The code that all bodies share asks it once how it
/// falls, and moves every other body as before.
pub(super) struct Bouncer {
    flags: ActorFlags,
    mass: i32,
    height: f64,
    rise: f64,
}

impl Bouncer {
    pub(super) fn of(actor: &RuntimeActor) -> Option<Self> {
        let flags = actor.flags();
        flags.bounces.then(|| Self {
            flags,
            mass: actor.state.map_or(0, |state| state.definition().mass),
            height: actor.height,
            rise: actor.momentum[2],
        })
    }

    /// Where it is after it moved to `feet_z`, and its vertical momentum. It
    /// turns around at the floor and the ceiling. `None` when it has no
    /// vertical momentum yet, as it then starts to fall like any other body.
    pub(super) fn fall(
        &self,
        mut feet_z: f64,
        floor: f64,
        ceiling: f64,
    ) -> Option<(f64, f64)> {
        if self.rise == 0.0 {
            return None;
        }
        let mut rise = self.rise;
        if wrapped_height(feet_z) <= floor {
            feet_z = floor;
            if rise < 0.0 {
                rise = floor_bounce(self.flags, self.mass, rise);
            }
        } else if !self.flags.no_gravity {
            rise = bouncer_gravity(self.mass, rise);
        }
        if wrapped_height(feet_z + self.height) > ceiling {
            rise = -self.rise.abs();
            feet_z = (ceiling - self.height).max(floor);
        }
        Some((feet_z, rise))
    }

    /// The same for a missile, which also lies still on the floor. `None`
    /// where it ends like any other: in a `sky`, or when a floor or ceiling
    /// catches it from behind.
    pub(super) fn missile_fall(
        &self,
        feet_z: f64,
        floor: f64,
        ceiling: f64,
        sky: bool,
    ) -> Option<(f64, f64)> {
        if self.rise == 0.0 && feet_z == floor {
            return Some((feet_z, 0.0));
        }
        let caught_by_floor = feet_z <= floor && self.rise > 0.0;
        let over_ceiling = feet_z > floor && feet_z + self.height > ceiling;
        if caught_by_floor || over_ceiling && (sky || self.rise < 0.0) {
            return None;
        }
        self.fall(feet_z, floor, ceiling)
    }
}

impl RuntimeLevel {
    /// What is left of the momentum of an actor after it hits a wall on its
    /// way to `destination`, or `None` if it does not bounce. All do on ice,
    /// a voodoo doll like the player. Source: `P_XYMovement` in MBF.
    pub(super) fn bounce_off_wall(
        &self,
        actor: &RuntimeActor,
        destination: MapPoint,
    ) -> Option<[f64; 2]> {
        let flags = actor.flags();
        if !flags.bounces && !self.friction_of(actor).is_ice() {
            return None;
        }
        let line = self.line(self.wall_struck(actor, destination)?)?;
        let along = [line.end.x - line.start.x, line.end.y - line.start.y];
        let [x, y, _] = actor.momentum;
        if actor.is_voodoo_doll() {
            player_bounce([x, y], along)
        } else if flags.bounces && flags.no_gravity {
            Some(full_bounce([x, y], along))
        } else {
            Some(body_bounce([x, y], along))
        }
    }
}

/// The vertical momentum a bouncer takes off with after it hits the floor
/// with `fall`: all of it turned around without gravity, less under it, until
/// it comes to rest.
fn floor_bounce(flags: ActorFlags, mass: i32, fall: f64) -> f64 {
    if flags.no_gravity {
        return -fall;
    }
    let kept = match (flags.float, flags.dropoff) {
        (false, _) => KEPT,
        (true, false) => KEPT_BY_FLOATERS,
        (true, true) => KEPT_BY_DROPPING_FLOATERS,
    };
    let rise = -fall * kept;
    if rise <= f64::from(mass) * FALL_PER_MASS * RESTING_TICS {
        0.0
    } else {
        rise
    }
}

/// The vertical momentum of a bouncer after a tic of gravity in the air. The
/// heavier it is, the faster it falls.
fn bouncer_gravity(mass: i32, rise: f64) -> f64 {
    rise - f64::from(mass) * FALL_PER_MASS
}

#[cfg(test)]
mod tests;
