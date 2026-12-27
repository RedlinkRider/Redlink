//! Icy and muddy floors.
//!
//! A line numbered 223 sets the friction of the sectors with its tag, by its
//! length, for as long as their type enables it. This is MBF's form of the
//! rule: friction belongs to the sector and works on every body, where Boom
//! set it for players alone. Source: `P_SpawnFriction`, `P_GetFriction` and
//! `P_GetMoveFactor`; only the facts are used.

use std::collections::BTreeMap;

use super::{
    PositionQueryInput, RuntimeLevel, RuntimeLine, RuntimeSector,
    RuntimeSectorId, approx_distance,
};
use crate::specials::LineAction;

/// One in the original's fixed-point numbers. Source: `FRACUNIT`.
const FRACTION_UNIT: i32 = 0x10000;
/// What a normal floor leaves of the momentum each tic. Source:
/// `ORIG_FRICTION`.
const NORMAL_KEPT: i32 = 0xE800;
/// The thrust of a normal floor. Source: `ORIG_FRICTION_FACTOR`.
const NORMAL_THRUST: i32 = 2048;
/// The least thrust any floor gives.
const MIN_THRUST: i32 = 32;
/// Momentum per tic above which mud gives twice the thrust; at twice and
/// four times this it doubles again. Source: `MORE_FRICTION_MOMENTUM`.
const FOOTING_SPEED: f64 = 15000.0 / FRACTION_UNIT as f64;

/// The momentum per tic a player needs to bounce off a wall on ice rather
/// than slide along it. Source: `P_HitSlideLine` in MBF.
const BOUNCE_SPEED: f64 = 4.0;

/// How a floor slows a body and how well the body can push off from it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Friction {
    /// What is left of the momentum each tic, of [`FRACTION_UNIT`].
    kept: i32,
    /// Thrust of a body at rest, of [`NORMAL_THRUST`].
    thrust: i32,
}

impl Friction {
    pub(crate) const NORMAL: Self =
        Self { kept: NORMAL_KEPT, thrust: NORMAL_THRUST };

    /// The friction a line of `length` map units sets: mud up to 100, ice
    /// above.
    fn of_length(length: i32) -> Self {
        let kept = 0x1EB8 * length / 0x80 + 0xD000;
        let thrust = if kept > NORMAL_KEPT {
            (0x10092 - kept) * 0x70 / 0x158
        } else {
            (kept - 0xDB34) * 0xA / 0x80
        };
        Self {
            kept: kept.clamp(0, FRACTION_UNIT),
            thrust: thrust.max(MIN_THRUST),
        }
    }

    pub(crate) const fn is_ice(self) -> bool {
        self.kept > NORMAL_KEPT
    }

    const fn is_mud(self) -> bool {
        self.kept < NORMAL_KEPT
    }

    /// The share of its momentum a body on the floor keeps each tic.
    pub(crate) fn kept(self) -> f64 {
        f64::from(self.kept) / f64::from(FRACTION_UNIT)
    }

    /// The share of its usual thrust a body with `momentum` per tic gets.
    /// In mud it starts slowly and finds better footing as it speeds up.
    pub(crate) fn thrust(self, momentum: [f64; 2]) -> f64 {
        f64::from(self.thrust_at(momentum)) / f64::from(NORMAL_THRUST)
    }

    fn thrust_at(self, momentum: [f64; 2]) -> i32 {
        let speed = approx_distance(momentum[0], momentum[1]);
        let footing = if !self.is_mud() || speed <= FOOTING_SPEED {
            1
        } else if speed <= 2.0 * FOOTING_SPEED {
            2
        } else if speed <= 4.0 * FOOTING_SPEED {
            4
        } else {
            8
        };
        self.thrust * footing
    }

    /// The step of a monster that walks `speed` units a step elsewhere:
    /// shorter in mud, but at least one unit. Source: `P_Move`.
    pub(crate) fn walking_step(self, speed: i32, momentum: [f64; 2]) -> f64 {
        if !self.is_mud() {
            return f64::from(speed);
        }
        let share =
            NORMAL_THRUST - (NORMAL_THRUST - self.thrust_at(momentum)) / 2;
        let step = share.saturating_mul(speed) / NORMAL_THRUST;
        f64::from(step.max(1))
    }
}

/// The friction lines give the sectors with their tag, the last line's if
/// several do. Source: `P_SpawnFriction`.
pub(super) fn sector_friction(
    lines: &[RuntimeLine],
    sectors: &[RuntimeSector],
) -> BTreeMap<usize, Friction> {
    let mut friction = BTreeMap::new();
    for line in lines {
        if line.special.action != LineAction::Friction {
            continue;
        }
        let along = [line.end.x - line.start.x, line.end.y - line.start.y];
        let set =
            Friction::of_length(approx_distance(along[0], along[1]) as i32);
        let tagged = sectors
            .iter()
            .enumerate()
            .filter(|(_, sector)| sector.tag == line.tag);
        friction.extend(tagged.map(|(index, _)| (index, set)));
    }
    friction
}

impl RuntimeLevel {
    /// The friction of the floors `body` stands on: the lowest, so that mud
    /// counts before ice. Floors it doesn't touch have no effect, except
    /// under deep water.
    pub(crate) fn friction_under(&self, body: PositionQueryInput) -> Friction {
        if self.sector_friction.is_empty() {
            return Friction::NORMAL;
        }
        let slippery = |id: RuntimeSectorId| {
            let sector = self.sector(id)?;
            let touches = body.feet_z <= sector.floor_height
                || self
                    .water_control(id)
                    .is_some_and(|water| body.feet_z <= water.floor_height);
            (sector.special.friction && touches)
                .then(|| self.sector_friction.get(&id.index()))?
                .copied()
        };
        self.sectors_reached(body)
            .into_iter()
            .filter_map(slippery)
            .min_by_key(|friction| friction.kept)
            .unwrap_or(Friction::NORMAL)
    }
}

/// What a wall that runs `along` leaves of the momentum of a player on ice
/// who hits it hard, closer to head-on than to along it: half, turned away.
/// `None` when they slide instead. Source: `P_HitSlideLine`.
pub(crate) fn player_bounce(
    momentum: [f64; 2],
    along: [f64; 2],
) -> Option<[f64; 2]> {
    let ([kept_x, kept_y], [into_x, into_y]) = split_at_wall(momentum, along);
    let head_on = into_x.hypot(into_y) > kept_x.hypot(kept_y);
    (head_on && approx_distance(momentum[0], momentum[1]) > BOUNCE_SPEED)
        .then_some([(kept_x - into_x) / 2.0, (kept_y - into_y) / 2.0])
}

/// What a wall that runs `along` leaves of the momentum of any other body on
/// ice and of a thing that bounces: all that runs along it, and half of the rest, turned away. Source:
/// `P_XYMovement` in MBF.
pub(crate) fn body_bounce(momentum: [f64; 2], along: [f64; 2]) -> [f64; 2] {
    let ([kept_x, kept_y], [into_x, into_y]) = split_at_wall(momentum, along);
    [kept_x - into_x / 2.0, kept_y - into_y / 2.0]
}

/// The momentum of a body that a wall running `along` turns away in full.
pub(crate) fn full_bounce(momentum: [f64; 2], along: [f64; 2]) -> [f64; 2] {
    let ([kept_x, kept_y], [into_x, into_y]) = split_at_wall(momentum, along);
    [kept_x - into_x, kept_y - into_y]
}

/// The parts of `momentum` along a wall and into it.
fn split_at_wall(
    [x, y]: [f64; 2],
    [along_x, along_y]: [f64; 2],
) -> ([f64; 2], [f64; 2]) {
    let length_squared = along_x * along_x + along_y * along_y;
    let share = if length_squared > 0.0 {
        (x * along_x + y * along_y) / length_squared
    } else {
        0.0
    };
    let kept = [share * along_x, share * along_y];
    (kept, [x - kept[0], y - kept[1]])
}

#[cfg(test)]
mod tests;
