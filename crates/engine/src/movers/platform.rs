//! Fixed-step platform movers.

use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

use super::floor::{
    FLOOR_SPEED, FloorMover, PlaneStepResult, next_higher_floor,
    next_lower_floor,
};
use super::occupants::MoverOccupant;
use super::{SectorMovers, stone_move_tic, target_sectors};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::specials::{LiftAction, LiftTarget, PlatformAction, SectorSpecial};

/// Motion phase of a classic platform.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PlatformPhase {
    /// Move the platform floor toward its upper destination.
    Up,
    /// Move the platform floor toward its lower destination.
    Down,
    /// Wait at an endpoint for the given number of fixed steps.
    Waiting {
        /// Whole simulation steps before reversing direction.
        remaining_steps: u32,
    },
    /// Stopped in stasis until a line action resumes the platform.
    InStasis,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
enum Cycle {
    DownWaitUpStay,
    Perpetual,
    RaiseAndChange,
    Toggle,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct PlatformMover {
    tag: i32,
    low: f64,
    high: f64,
    speed: f64,
    wait_steps: u32,
    cycle: Cycle,
    pub(super) phase: PlatformPhase,
    after_wait: PlatformPhase,
    paused_phase: PlatformPhase,
}

impl SectorMovers {
    pub(crate) fn start_platforms(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: PlatformAction,
    ) -> usize {
        let Some(line) = level.line(line) else { return 0 };
        let tag = line.tag;
        let front_flat = line
            .front
            .and_then(|id| level.sector(id))
            .map(|sector| sector.floor_flat);
        let perpetual = matches!(
            action,
            PlatformAction::Lift(LiftAction {
                target: LiftTarget::Perpetual,
                ..
            })
        );
        if perpetual || action == PlatformAction::Toggle {
            self.resume_tagged_platforms(tag);
        }
        let sectors = target_sectors(level, line);
        let mut count = 0;
        for sector in sectors {
            if !self.floor_slot_available(level, sector) {
                continue;
            }
            let starts_up = perpetual && level.random_mut().byte() & 1 == 0;
            let Some(platform) = PlatformMover::start(
                level,
                sector,
                tag,
                action,
                starts_up,
                self.clock.rate(),
            ) else {
                continue;
            };
            if let (Some(flat), Some(target)) =
                (front_flat, level.sector_mut(sector))
            {
                match action {
                    PlatformAction::RaiseByAndChange { .. } => {
                        target.floor_flat = flat
                    }
                    PlatformAction::RaiseToNextAndChange => {
                        target.floor_flat = flat;
                        target.special = SectorSpecial::NONE;
                    }
                    _ => {}
                }
            }
            self.platforms.insert(sector, platform);
            let sound = match platform.cycle {
                Cycle::RaiseAndChange => Some(SoundEffect::StoneMove),
                Cycle::Toggle => None,
                _ => Some(SoundEffect::PlatformStart),
            };
            if let Some(sound) = sound {
                level.emit_sector_sound(sector, sound);
            }
            count += 1;
        }
        count
    }

    pub(crate) fn stop_tagged_platforms(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
    ) -> usize {
        let Some(tag) = level.line(line).map(|line| line.tag) else {
            return 0;
        };
        let mut count = 0;
        for platform in self.platforms.values_mut().filter(|p| p.tag == tag) {
            if platform.phase == PlatformPhase::InStasis {
                continue;
            }
            platform.pause();
            count += 1;
        }
        count
    }

    /// Lets stopped platforms go on and toggles go the other way, whichever of
    /// the two the line is for. Source: `P_ActivateInStasis`.
    fn resume_tagged_platforms(&mut self, tag: i32) {
        for platform in self.platforms.values_mut().filter(|p| p.tag == tag) {
            if platform.phase == PlatformPhase::InStasis {
                platform.phase = match (platform.cycle, platform.paused_phase) {
                    (Cycle::Toggle, PlatformPhase::Down) => PlatformPhase::Up,
                    (Cycle::Toggle, _) => PlatformPhase::Down,
                    (_, paused) => paused,
                };
            }
        }
    }
}

/// Where and how a platform travels, as its action sets it.
struct Travel {
    low: f64,
    high: f64,
    speed: f64,
    /// Seconds at an end, at least one step.
    wait_seconds: f64,
    cycle: Cycle,
    phase: PlatformPhase,
}

impl Travel {
    fn new(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        action: PlatformAction,
        starts_up: bool,
    ) -> Option<Self> {
        let current = level.sector(id)?.floor_height;
        let travel = match action {
            PlatformAction::Lift(lift) => {
                let low = match lift.target {
                    LiftTarget::LowestFloor | LiftTarget::Perpetual => {
                        surrounding_floor_height(level, id, current, f64::min)
                    }
                    LiftTarget::NextLowerFloor => {
                        next_lower_floor(level, id, current)
                    }
                    LiftTarget::LowestCeiling => level
                        .neighbours(id)
                        .map(|other| other.ceiling_height)
                        .fold(current, f64::min),
                };
                let perpetual = lift.target == LiftTarget::Perpetual;
                Self {
                    low,
                    high: if perpetual {
                        surrounding_floor_height(level, id, current, f64::max)
                    } else {
                        current
                    },
                    speed: lift.speed,
                    wait_seconds: lift.wait_seconds,
                    cycle: if perpetual {
                        Cycle::Perpetual
                    } else {
                        Cycle::DownWaitUpStay
                    },
                    phase: if starts_up {
                        PlatformPhase::Up
                    } else {
                        PlatformPhase::Down
                    },
                }
            }
            PlatformAction::RaiseByAndChange { units } => {
                Self::raise_and_change(current, current + f64::from(units))
            }
            PlatformAction::RaiseToNextAndChange => Self::raise_and_change(
                current,
                next_higher_floor(level, id, current),
            ),
            // The names are those of the source: the low end is the ceiling.
            PlatformAction::Toggle => Self {
                low: level.sector(id)?.ceiling_height,
                high: current,
                speed: LiftAction::PERPETUAL.speed,
                wait_seconds: 0.0,
                cycle: Cycle::Toggle,
                phase: PlatformPhase::Down,
            },
            PlatformAction::Stop => return None,
        };
        Some(travel)
    }

    const fn raise_and_change(low: f64, high: f64) -> Self {
        Self {
            low,
            high,
            speed: FLOOR_SPEED / 2.,
            wait_seconds: 0.0,
            cycle: Cycle::RaiseAndChange,
            phase: PlatformPhase::Up,
        }
    }
}

impl PlatformMover {
    fn start(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        tag: i32,
        action: PlatformAction,
        starts_up: bool,
        rate: SimulationRate,
    ) -> Option<Self> {
        let Travel { low, high, speed, wait_seconds, cycle, phase } =
            Travel::new(level, id, action, starts_up)?;
        Some(Self {
            tag,
            low,
            high,
            speed,
            wait_steps: rate.steps_for(wait_seconds).max(1),
            cycle,
            phase,
            after_wait: phase,
            paused_phase: phase,
        })
    }

    /// Returns whether this platform retains ownership of its sector.
    pub(super) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        id: RuntimeSectorId,
        occupant: Option<&mut impl MoverOccupant>,
        rate: SimulationRate,
    ) -> bool {
        match self.phase {
            PlatformPhase::InStasis => true,
            PlatformPhase::Waiting { remaining_steps } => {
                if remaining_steps <= 1 {
                    self.phase = self.after_wait;
                    level.emit_sector_sound(id, SoundEffect::PlatformStart);
                } else {
                    self.phase = PlatformPhase::Waiting {
                        remaining_steps: remaining_steps - 1,
                    };
                }
                true
            }
            PlatformPhase::Up => {
                let result = FloorMover::plane(self.high, self.speed, true)
                    .step(level, id, occupant, rate);
                if self.cycle == Cycle::RaiseAndChange && stone_move_tic(level)
                {
                    level.emit_sector_sound(id, SoundEffect::StoneMove);
                }
                match result {
                    PlaneStepResult::Blocked => {
                        // A non-crushing rising platform turns downward at once.
                        self.phase = PlatformPhase::Down;
                        level.emit_sector_sound(id, SoundEffect::PlatformStart);
                        true
                    }
                    PlaneStepResult::Moving => true,
                    PlaneStepResult::Arrived if self.cycle == Cycle::Toggle => {
                        self.pause();
                        true
                    }
                    PlaneStepResult::Arrived
                        if self.cycle == Cycle::Perpetual =>
                    {
                        self.wait(PlatformPhase::Down);
                        level.emit_sector_sound(id, SoundEffect::PlatformStop);
                        true
                    }
                    PlaneStepResult::Arrived => {
                        level.emit_sector_sound(id, SoundEffect::PlatformStop);
                        false
                    }
                }
            }
            PlatformPhase::Down => {
                match FloorMover::plane(self.low, self.speed, false)
                    .step(level, id, occupant, rate)
                {
                    PlaneStepResult::Blocked | PlaneStepResult::Moving => true,
                    // QUIRK: a body in the way keeps the floor down, but the
                    // toggle counts as done, so it takes two more to try again.
                    PlaneStepResult::Arrived if self.cycle == Cycle::Toggle => {
                        self.pause();
                        true
                    }
                    PlaneStepResult::Arrived => {
                        self.wait(PlatformPhase::Up);
                        level.emit_sector_sound(id, SoundEffect::PlatformStop);
                        self.cycle != Cycle::RaiseAndChange
                            || level.profile().changing_platforms_retry()
                    }
                }
            }
        }
    }

    fn pause(&mut self) {
        self.paused_phase = self.phase;
        self.phase = PlatformPhase::InStasis;
    }

    fn wait(&mut self, resume_phase: PlatformPhase) {
        self.after_wait = resume_phase;
        self.phase =
            PlatformPhase::Waiting { remaining_steps: self.wait_steps };
    }
}

fn surrounding_floor_height(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    current: f64,
    choose: fn(f64, f64) -> f64,
) -> f64 {
    level
        .neighbours(id)
        .fold(current, |height, sector| choose(height, sector.floor_height))
}

#[cfg(test)]
mod tests;
