//! Classic ceiling movement, crushers and stopping them by tag.

use super::door::{occupant_fits, set_ceiling};
use super::occupants::{
    MoverOccupant, crusher_damage_due, damage_crushed_occupants,
    has_crushed_occupants,
};
use super::{SectorMovers, UseOutcome, stone_move_tic};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::specials::{CeilingAction, FloorAction, FloorTarget};
use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

const CEILING_SPEED: f64 = 35.0;
/// How fast a ceiling goes on down once a body is in its way. Fast crushers
/// keep their speed. Source: `T_MoveCeiling`.
const SQUEEZING_SPEED: f64 = CEILING_SPEED / 8.0;
/// The gap a crusher leaves between floor and ceiling.
pub(super) const CRUSHER_CLEARANCE: f64 = 8.0;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct CeilingMover {
    tag: i32,
    action: CeilingAction,
    destination: f64,
    top_height: f64,
    bottom_height: f64,
    speed: f64,
    stopped: bool,
    going_up: bool,
    damage_tic_remainder: f64,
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
            let mut count = 0;
            for mover in self
                .ceilings
                .values_mut()
                .filter(|mover| mover.tag == tag && !mover.stopped)
            {
                mover.stopped = true;
                count += 1;
            }
            return if count > 0 {
                UseOutcome::MoversStopped { line, count }
            } else {
                UseOutcome::NoEffect { line }
            };
        }
        if action.is_crusher() {
            self.restart_stopped_ceilings(tag);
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
            let lower = FloorAction::lower(FloorTarget::LowestFloor);
            self.start_tagged_floors(level, line, lower);
        }
        UseOutcome::CeilingsStarted { line, count }.unless_none()
    }

    /// Lets every stopped ceiling tagged `tag` go on the way it went. Source:
    /// `P_ActivateInStasisCeiling`.
    fn restart_stopped_ceilings(&mut self, tag: i32) {
        for mover in self.ceilings.values_mut().filter(|mover| mover.tag == tag)
        {
            mover.stopped = false;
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
        let floor_height = sector.floor_height;
        let ceiling_height = sector.ceiling_height;
        let destination = match action {
            CeilingAction::LowerToFloor => floor_height,
            CeilingAction::LowerToFloorWithClearance => {
                floor_height + CRUSHER_CLEARANCE
            }
            CeilingAction::RaiseToHighestAndLowerFloor => level
                .neighbours(id)
                .map(|other| other.ceiling_height)
                .reduce(f64::max)
                .unwrap_or(ceiling_height),
            CeilingAction::CrushAndRaise
            | CeilingAction::FastCrushAndRaise
            | CeilingAction::SilentCrushAndRaise => {
                floor_height + CRUSHER_CLEARANCE
            }
            CeilingAction::Stop => return None,
        };
        let speed = match action {
            CeilingAction::FastCrushAndRaise => CEILING_SPEED * 2.0,
            _ => CEILING_SPEED,
        };
        Some(Self {
            tag,
            action,
            destination,
            top_height: ceiling_height,
            bottom_height: floor_height + CRUSHER_CLEARANCE,
            speed,
            stopped: false,
            going_up: action == CeilingAction::RaiseToHighestAndLowerFloor,
            damage_tic_remainder: 0.0,
        })
    }

    /// Returns whether the ceiling retains its mover slot after this step.
    pub(super) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        occupant: Option<&mut impl MoverOccupant>,
        rate: SimulationRate,
    ) -> bool {
        if self.stopped {
            return true;
        }
        let Some(sector) = level.sector(id) else { return false };
        let current = sector.ceiling_height;
        let destination =
            if !self.going_up && level.profile().planes_hold_at_obstacles() {
                self.destination.max(sector.floor_height)
            } else {
                self.destination
            };
        let crusher = self.action.is_crusher();
        let step = self.speed * rate.step_seconds();
        let attempted =
            if self.going_up { current + step } else { current - step };
        let arrived = self.reaches(destination, attempted);
        let next = if arrived { destination } else { attempted };
        set_ceiling(level, id, next);
        let does_not_fit =
            next < current && !occupant_fits(level, id, occupant.as_deref());
        if does_not_fit && !crusher {
            set_ceiling(level, id, current);
            if !arrived
                && self.action == CeilingAction::LowerToFloorWithClearance
            {
                self.speed = SQUEEZING_SPEED;
            }
        }
        let squeezed = crusher
            && next < current
            && has_crushed_occupants(level, id, occupant.as_deref());
        if squeezed && self.action != CeilingAction::FastCrushAndRaise {
            self.speed = SQUEEZING_SPEED;
        }
        if squeezed && crusher_damage_due(&mut self.damage_tic_remainder, rate)
        {
            damage_crushed_occupants(level, id, occupant);
        }
        if self.action == CeilingAction::SilentCrushAndRaise {
            if arrived {
                level.emit_sector_sound(id, SoundEffect::PlatformStop);
            }
        } else if stone_move_tic(level) {
            level.emit_sector_sound(id, SoundEffect::StoneMove);
        }
        !arrived || self.arrive()
    }

    /// Whether a move to `attempted` reaches `destination`. A crusher also
    /// arrives when it lands on it exactly.
    fn reaches(&self, destination: f64, attempted: f64) -> bool {
        match (self.going_up, self.action.is_crusher()) {
            (true, true) => attempted >= destination,
            (true, false) => attempted > destination,
            (false, true) => attempted <= destination,
            (false, false) => attempted < destination,
        }
    }

    /// Turns a crusher around at the end of its move. Returns whether the
    /// ceiling keeps its mover, which only a crusher does.
    fn arrive(&mut self) -> bool {
        match self.action {
            CeilingAction::CrushAndRaise
            | CeilingAction::FastCrushAndRaise
            | CeilingAction::SilentCrushAndRaise => {
                if self.action != CeilingAction::FastCrushAndRaise {
                    self.speed = CEILING_SPEED;
                }
                self.going_up = !self.going_up;
                self.destination = if self.going_up {
                    self.top_height
                } else {
                    self.bottom_height
                };
                true
            }
            _ => false,
        }
    }
}
