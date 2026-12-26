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
    RuntimeSectorId,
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
        let speed = approx_distance(momentum);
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
    pub(crate) fn walking_step(self, speed: u8, momentum: [f64; 2]) -> f64 {
        if !self.is_mud() {
            return f64::from(speed);
        }
        let share =
            NORMAL_THRUST - (NORMAL_THRUST - self.thrust_at(momentum)) / 2;
        let step = share * i32::from(speed) / NORMAL_THRUST;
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
        let set = Friction::of_length(approx_distance(along) as i32);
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
    /// counts before ice. Floors it doesn't touch have no effect.
    pub(crate) fn friction_under(&self, body: PositionQueryInput) -> Friction {
        if self.sector_friction.is_empty() {
            return Friction::NORMAL;
        }
        let slippery = |id: RuntimeSectorId| {
            let sector = self.sector(id)?;
            (sector.special.friction && body.feet_z <= sector.floor_height)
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

/// The original's cheap distance: the sum of the axes less half the smaller.
/// Source: `P_AproxDistance`.
fn approx_distance([x, y]: [f64; 2]) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    x + y - x.min(y) / 2.0
}

#[cfg(test)]
mod tests;
