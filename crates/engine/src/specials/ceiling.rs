//! Single-pass classic ceiling movement and tag-scoped stops.

use super::door::{occupant_fits, set_ceiling};
use super::{
    CeilingAction, FloorAction, MoverOccupant, SectorMovers, SimulationRate,
    UseOutcome,
};
use crate::level::{RuntimeLevel, RuntimeSectorId};

const CEILING_SPEED: f64 = 35.0;
const CRUSHER_CLEARANCE: f64 = 8.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct CeilingMover {
    tag: i32,
    action: CeilingAction,
    destination: f64,
    speed: f64,
    stopped: bool,
}

impl SectorMovers {
    pub(super) fn run_ceiling_action(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: CeilingAction,
    ) -> UseOutcome {
        let Some(tag) = level.line(line).map(|line| line.tag) else {
            return UseOutcome::NoEffect { line };
        };
        if action == CeilingAction::Stop {
            for mover in
                self.ceilings.values_mut().filter(|mover| mover.tag == tag)
            {
                mover.stopped = true;
            }
            return UseOutcome::NoEffect { line };
        }
        let mut count = 0;
        for id in level.tagged_sectors(tag) {
            if self.ceiling_slot_available(level, id)
                && let Some(mover) = CeilingMover::start(level, id, tag, action)
            {
                self.ceilings.insert(id, mover);
                count += 1;
            }
        }
        if action == CeilingAction::RaiseToHighestAndLowerFloor {
            self.start_tagged_floors(level, line, FloorAction::LowerToLowest);
        }
        if count == 0 {
            UseOutcome::NoEffect { line }
        } else {
            UseOutcome::CeilingsStarted { line, count }
        }
    }
}

impl CeilingMover {
    fn start(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        tag: i32,
        action: CeilingAction,
    ) -> Option<Self> {
        let sector = level.sector(id)?;
        let destination = match action {
            CeilingAction::LowerToFloor => sector.floor_height,
            CeilingAction::LowerToFloorWithClearance => {
                sector.floor_height + CRUSHER_CLEARANCE
            }
            CeilingAction::RaiseToHighestAndLowerFloor => level
                .lines()
                .filter(|line| line.has_two_sided_flag())
                .filter_map(|line| match (line.front, line.back) {
                    (Some(front), Some(back)) if front == id => {
                        level.sector(back)
                    }
                    (Some(front), Some(back)) if back == id => {
                        level.sector(front)
                    }
                    _ => None,
                })
                .map(|other| other.ceiling_height)
                .reduce(f64::max)
                .unwrap_or(sector.ceiling_height),
            CeilingAction::Stop => return None,
        };
        Some(Self {
            tag,
            action,
            destination,
            speed: CEILING_SPEED,
            stopped: false,
        })
    }

    /// Returns whether the ceiling retains its mover slot after this step.
    pub(super) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        occupant: Option<&impl MoverOccupant>,
        rate: SimulationRate,
    ) -> bool {
        if self.stopped {
            return true;
        }
        let Some(sector) = level.sector(id) else { return false };
        let current = sector.ceiling_height;
        let rising = self.action == CeilingAction::RaiseToHighestAndLowerFloor;
        let step = self.speed * rate.step_seconds();
        let attempted = if rising { current + step } else { current - step };
        let arrived = if rising {
            attempted > self.destination
        } else {
            attempted < self.destination
        };
        let next = if arrived { self.destination } else { attempted };
        set_ceiling(level, id, next);
        if next < current
            && occupant.is_some_and(|occupant| !occupant_fits(level, occupant))
        {
            set_ceiling(level, id, current);
            if !arrived
                && self.action == CeilingAction::LowerToFloorWithClearance
            {
                self.speed = CEILING_SPEED / 8.0;
            }
        }
        !arrived
    }
}
