//! Classic ceiling movement, crushers and stopping them by tag.

use super::door::{occupant_fits, set_ceiling};
use super::occupants::{
    MoverOccupant, crusher_damage_due, damage_crushed_occupants,
    has_crushed_occupants,
};
use super::{SectorMovers, UseOutcome, stone_move_tic};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::specials::{
    CeilingAction, CeilingMove, CeilingTarget, CrusherAction, CrusherSound,
    FloorAction, FloorTarget, PlaneDirection,
};
use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

/// How fast a ceiling goes on down once a body is in its way. Fast crushers
/// keep their speed. Source: `T_MoveCeiling`.
const SQUEEZING_SPEED: f64 = CeilingMove::CLASSIC_SPEED / 8.0;
/// The gap a crusher leaves between floor and ceiling.
pub(super) const CRUSHER_CLEARANCE: f64 = 8.0;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct CeilingMover {
    tag: i32,
    motion: Motion,
    destination: f64,
    speed: f64,
    stopped: bool,
    going_up: bool,
    damage_tic_remainder: f64,
}

/// What a ceiling does at a body and at the end of its way.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
enum Motion {
    /// Goes one way and is done.
    Once { slows: bool },
    /// Turns around at `top` and `bottom`.
    Crusher { action: CrusherAction, top: f64, bottom: f64 },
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
        if matches!(action, CeilingAction::Crush(_)) {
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
        if action == CeilingAction::RaiseAndLowerFloor {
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
        let ceiling = level.sector(id)?.ceiling_height;
        let bottom = level.sector(id)?.floor_height + CRUSHER_CLEARANCE;
        let once = |movement: CeilingMove| {
            Some(Self {
                tag,
                motion: Motion::Once { slows: movement.slows },
                destination: ceiling_destination(level, id, movement)?,
                speed: movement.speed,
                stopped: false,
                going_up: movement.direction == PlaneDirection::Up,
                damage_tic_remainder: 0.0,
            })
        };
        match action {
            CeilingAction::Move(movement) => once(movement),
            CeilingAction::RaiseAndLowerFloor => {
                once(CeilingMove::raise(CeilingTarget::HighestCeiling))
            }
            CeilingAction::Crush(action) => Some(Self {
                tag,
                motion: Motion::Crusher { action, top: ceiling, bottom },
                destination: bottom,
                speed: action.speed,
                stopped: false,
                going_up: false,
                damage_tic_remainder: 0.0,
            }),
            CeilingAction::Stop => None,
        }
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
        let crusher = matches!(self.motion, Motion::Crusher { .. });
        let slows = match self.motion {
            Motion::Once { slows } => slows,
            Motion::Crusher { action, .. } => action.slows,
        };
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
            if !arrived && slows {
                self.speed = SQUEEZING_SPEED;
            }
        }
        let squeezed = crusher
            && next < current
            && has_crushed_occupants(level, id, occupant.as_deref());
        if squeezed && slows {
            self.speed = SQUEEZING_SPEED;
        }
        if squeezed && crusher_damage_due(&mut self.damage_tic_remainder, rate)
        {
            damage_crushed_occupants(level, id, occupant);
        }
        if self.turns_only_are_heard() {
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
        match (self.going_up, matches!(self.motion, Motion::Crusher { .. })) {
            (true, true) => attempted >= destination,
            (true, false) => attempted > destination,
            (false, true) => attempted <= destination,
            (false, false) => attempted < destination,
        }
    }

    /// Turns a crusher around at the end of its move. Returns whether the
    /// ceiling keeps its mover, which only a crusher does.
    fn arrive(&mut self) -> bool {
        let Motion::Crusher { action, top, bottom } = self.motion else {
            return false;
        };
        self.speed = action.speed;
        self.going_up = !self.going_up;
        self.destination = if self.going_up { top } else { bottom };
        true
    }

    const fn turns_only_are_heard(&self) -> bool {
        matches!(
            self.motion,
            Motion::Crusher {
                action: CrusherAction { sound: CrusherSound::AtTurns, .. },
                ..
            }
        )
    }
}

/// The height `movement` takes the ceiling of sector `id` to.
fn ceiling_destination(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    movement: CeilingMove,
) -> Option<f64> {
    let sector = level.sector(id)?;
    Some(match movement.target {
        CeilingTarget::HighestCeiling => level
            .neighbours(id)
            .map(|other| other.ceiling_height)
            .reduce(f64::max)
            .unwrap_or(sector.ceiling_height),
        CeilingTarget::Floor => sector.floor_height,
        CeilingTarget::AboveFloor => sector.floor_height + CRUSHER_CLEARANCE,
    })
}
