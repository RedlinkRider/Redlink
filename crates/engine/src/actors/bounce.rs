//! Bouncing of things with MBF's `BOUNCES` flag, such as grenades. As in
//! Helion, it works under every compatibility level. Source: `P_ZMovement`
//! and `P_XYMovement` in MBF.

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

/// The vertical momentum a bouncer takes off with after it hits the floor
/// with `fall`: all of it turned around without gravity, less under it, until
/// it comes to rest.
pub(super) fn floor_bounce(flags: ActorFlags, mass: i32, fall: f64) -> f64 {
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
pub(super) fn bouncer_gravity(mass: i32, rise: f64) -> f64 {
    rise - f64::from(mass) * FALL_PER_MASS
}

#[cfg(test)]
mod tests;
