//! Elevators, which move the floor and ceiling of a sector together.

use serde::{Deserialize, Serialize};

use super::door::{occupant_fits, set_ceiling};
use super::floor::{
    FloorMover, PlaneStepResult, next_higher_floor, next_lower_floor,
};
use super::occupants::MoverOccupant;
use super::{SectorMovers, target_sectors};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::specials::ElevatorTarget;

/// Four units a tic. Source: `ELEVATORSPEED`.
const SPEED: f64 = 4.0 * 35.0;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct ElevatorMover {
    floor: f64,
    ceiling: f64,
    rising: bool,
}

impl SectorMovers {
    /// Starts an elevator in every tagged sector with neither plane moving, and
    /// returns how many there are. Source: `EV_DoElevator`.
    pub(crate) fn start_elevators(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        target: ElevatorTarget,
    ) -> usize {
        let Some(line) = level.line(line) else { return 0 };
        let front = line.front.and_then(|id| level.sector(id));
        let mut count = 0;
        for id in target_sectors(level, line) {
            if !self.floor_slot_available(level, id)
                || !self.ceiling_slot_available(level, id)
            {
                continue;
            }
            let Some(sector) = level.sector(id) else { continue };
            let current = sector.floor_height;
            let (floor, rising) = match target {
                ElevatorTarget::NextHigherFloor => {
                    (next_higher_floor(level, id, current), true)
                }
                ElevatorTarget::NextLowerFloor => {
                    (next_lower_floor(level, id, current), false)
                }
                ElevatorTarget::LineFront => {
                    let Some(front) = front else { continue };
                    (front.floor_height, front.floor_height > current)
                }
            };
            let ceiling = floor + sector.ceiling_height - current;
            self.elevators.insert(id, ElevatorMover { floor, ceiling, rising });
            count += 1;
        }
        count
    }
}

impl ElevatorMover {
    /// Moves the plane ahead first, and the other one only if nothing stopped
    /// it. Source: `T_MoveElevator`.
    pub(super) fn step(
        self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        occupant: Option<&mut impl MoverOccupant>,
        rate: SimulationRate,
    ) -> PlaneStepResult {
        let mut floor = FloorMover::plane(self.floor, SPEED, self.rising);
        if self.rising {
            // QUIRK: the floor needs room for its own step before the ceiling
            // makes way, so a cabin barely as tall as its rider stays put.
            let mut occupant = occupant;
            match floor.step(level, id, occupant.as_deref_mut(), rate) {
                PlaneStepResult::Blocked => PlaneStepResult::Blocked,
                _ => self.step_ceiling(level, id, occupant.as_deref(), rate),
            }
        } else {
            match self.step_ceiling(level, id, occupant.as_deref(), rate) {
                PlaneStepResult::Blocked => PlaneStepResult::Blocked,
                _ => floor.step(level, id, occupant, rate),
            }
        }
    }

    fn step_ceiling(
        self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        occupant: Option<&impl MoverOccupant>,
        rate: SimulationRate,
    ) -> PlaneStepResult {
        let Some(sector) = level.sector(id) else {
            return PlaneStepResult::Arrived;
        };
        let current = sector.ceiling_height;
        let distance = SPEED * rate.step_seconds();
        let (next, arrived) = if self.rising {
            let proposed = current + distance;
            (proposed.min(self.ceiling), proposed > self.ceiling)
        } else {
            let destination = self.ceiling.max(sector.floor_height);
            let proposed = current - distance;
            (proposed.max(destination), proposed < destination)
        };
        set_ceiling(level, id, next);
        let fits = next >= current || occupant_fits(level, id, occupant);
        if !fits {
            set_ceiling(level, id, current);
        }
        // As for a floor, a last step ends the move even when it is taken back.
        if arrived {
            PlaneStepResult::Arrived
        } else if fits {
            PlaneStepResult::Moving
        } else {
            PlaneStepResult::Blocked
        }
    }
}

#[cfg(test)]
mod tests;
