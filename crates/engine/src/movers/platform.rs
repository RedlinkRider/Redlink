//! Fixed-step classic platform movers for tagged sectors.

use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

use super::floor::{
    FLOOR_SPEED, FloorMover, PlaneStepResult, next_higher_floor,
};
use super::occupants::MoverOccupant;
use super::{SectorMovers, stone_move_tic};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::specials::{PlatformAction, SectorSpecial};

const PLATFORM_WAIT_SECONDS: f64 = 3.0;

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
    pub(super) fn start_tagged_platforms(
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
        if action == PlatformAction::PerpetualRaise {
            self.resume_tagged_platforms(tag);
        }
        let sectors: Vec<_> = level.tagged_sectors(tag).collect();
        let mut count = 0;
        for sector in sectors {
            if !self.floor_slot_available(level, sector) {
                continue;
            }
            let starts_up = action == PlatformAction::PerpetualRaise
                && level.random_mut().byte() & 1 == 0;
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
            let sound = if platform.cycle == Cycle::RaiseAndChange {
                SoundEffect::StoneMove
            } else {
                SoundEffect::PlatformStart
            };
            level.emit_sector_sound(sector, sound);
            count += 1;
        }
        count
    }

    pub(super) fn stop_tagged_platforms(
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
            platform.paused_phase = platform.phase;
            platform.phase = PlatformPhase::InStasis;
            count += 1;
        }
        count
    }

    fn resume_tagged_platforms(&mut self, tag: i32) {
        for platform in self.platforms.values_mut().filter(|p| p.tag == tag) {
            if platform.phase == PlatformPhase::InStasis {
                platform.phase = platform.paused_phase;
            }
        }
    }
}

/// Where and how a platform travels, as its action sets it.
struct Travel {
    low: f64,
    high: f64,
    speed: f64,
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
        let lowest = || surrounding_floor_height(level, id, current, f64::min);
        let travel = match action {
            PlatformAction::DownWaitUpStay => Self {
                low: lowest(),
                high: current,
                speed: FLOOR_SPEED * 4.0,
                cycle: Cycle::DownWaitUpStay,
                phase: PlatformPhase::Down,
            },
            PlatformAction::BlazingDownWaitUpStay => Self {
                low: lowest(),
                high: current,
                speed: FLOOR_SPEED * 8.0,
                cycle: Cycle::DownWaitUpStay,
                phase: PlatformPhase::Down,
            },
            PlatformAction::PerpetualRaise => Self {
                low: lowest(),
                high: surrounding_floor_height(level, id, current, f64::max),
                speed: FLOOR_SPEED,
                cycle: Cycle::Perpetual,
                phase: if starts_up {
                    PlatformPhase::Up
                } else {
                    PlatformPhase::Down
                },
            },
            PlatformAction::RaiseByAndChange { units } => {
                Self::raise_and_change(current, current + f64::from(units))
            }
            PlatformAction::RaiseToNextAndChange => Self::raise_and_change(
                current,
                next_higher_floor(level, id, current),
            ),
            PlatformAction::Stop => return None,
        };
        Some(travel)
    }

    const fn raise_and_change(low: f64, high: f64) -> Self {
        Self {
            low,
            high,
            speed: FLOOR_SPEED / 2.,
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
        let Travel { low, high, speed, cycle, phase } =
            Travel::new(level, id, action, starts_up)?;
        let wait_steps = if cycle == Cycle::RaiseAndChange {
            1
        } else {
            rate.steps_for(PLATFORM_WAIT_SECONDS).max(1)
        };
        Some(Self {
            tag,
            low,
            high,
            speed,
            wait_steps,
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
                    PlaneStepResult::Arrived => {
                        self.wait(PlatformPhase::Up);
                        level.emit_sector_sound(id, SoundEffect::PlatformStop);
                        true
                    }
                }
            }
        }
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
