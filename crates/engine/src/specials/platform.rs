//! Fixed-step classic platform movers for tagged sectors.

use super::floor::{FLOOR_SPEED, FloorMover, PlaneStepResult};
use super::occupants::MoverOccupant;
use super::{PlatformAction, SectorMovers, SectorSpecial, SimulationRate};
use crate::level::{RuntimeLevel, RuntimeSectorId};

const PLATFORM_WAIT_SECONDS: f64 = 3.0;

/// Motion phase of a classic platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlatformPhase {
    Up,
    Down,
    Waiting { remaining_steps: u32 },
    InStasis,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Cycle {
    DownWaitUpStay,
    Perpetual,
    RaiseAndChange,
}

#[derive(Clone, Copy, Debug)]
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

pub(super) fn initial_direction(random: &mut u32) -> bool {
    *random ^= *random << 13;
    *random ^= *random >> 17;
    *random ^= *random << 5;
    *random & 1 != 0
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
                && initial_direction(&mut self.platform_random);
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

impl PlatformMover {
    fn start(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        tag: i32,
        action: PlatformAction,
        starts_up: bool,
        rate: SimulationRate,
    ) -> Option<Self> {
        let current = level.sector(id)?.floor_height;
        let (low, high, speed, cycle, phase) = match action {
            PlatformAction::DownWaitUpStay
            | PlatformAction::BlazingDownWaitUpStay => {
                let low =
                    surrounding_floor_height(level, id, current, f64::min);
                let speed = if action == PlatformAction::BlazingDownWaitUpStay {
                    FLOOR_SPEED * 8.0
                } else {
                    FLOOR_SPEED * 4.0
                };
                (
                    low,
                    current,
                    speed,
                    Cycle::DownWaitUpStay,
                    PlatformPhase::Down,
                )
            }
            PlatformAction::PerpetualRaise => (
                surrounding_floor_height(level, id, current, f64::min),
                surrounding_floor_height(level, id, current, f64::max),
                FLOOR_SPEED,
                Cycle::Perpetual,
                if starts_up { PlatformPhase::Up } else { PlatformPhase::Down },
            ),
            PlatformAction::RaiseByAndChange { units } => (
                current,
                current + f64::from(units),
                FLOOR_SPEED / 2.,
                Cycle::RaiseAndChange,
                PlatformPhase::Up,
            ),
            PlatformAction::RaiseToNextAndChange => {
                let high = level
                    .lines()
                    .filter_map(|line| match (line.front, line.back) {
                        (Some(front), Some(back)) if front == id => {
                            level.sector(back)
                        }
                        (Some(front), Some(back)) if back == id => {
                            level.sector(front)
                        }
                        _ => None,
                    })
                    .map(|sector| sector.floor_height)
                    .filter(|&floor| floor > current)
                    .reduce(f64::min)
                    .unwrap_or(current);
                (
                    current,
                    high,
                    FLOOR_SPEED / 2.,
                    Cycle::RaiseAndChange,
                    PlatformPhase::Up,
                )
            }
            PlatformAction::Stop => return None,
        };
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
                } else {
                    self.phase = PlatformPhase::Waiting {
                        remaining_steps: remaining_steps - 1,
                    };
                }
                true
            }
            PlatformPhase::Up => {
                match FloorMover::plane(self.high, self.speed, true)
                    .step(level, id, occupant, rate)
                {
                    PlaneStepResult::Blocked => {
                        // A non-crushing rising platform turns downward at once.
                        self.phase = PlatformPhase::Down;
                        true
                    }
                    PlaneStepResult::Moving => true,
                    PlaneStepResult::Arrived
                        if self.cycle == Cycle::Perpetual =>
                    {
                        self.wait(PlatformPhase::Down);
                        true
                    }
                    PlaneStepResult::Arrived => false,
                }
            }
            PlatformPhase::Down => {
                match FloorMover::plane(self.low, self.speed, false)
                    .step(level, id, occupant, rate)
                {
                    PlaneStepResult::Blocked | PlaneStepResult::Moving => true,
                    PlaneStepResult::Arrived => {
                        self.wait(PlatformPhase::Up);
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
    level.lines().fold(current, |height, line| {
        let neighbour = match (line.front, line.back) {
            (Some(front), Some(back)) if front == id => Some(back),
            (Some(front), Some(back)) if back == id => Some(front),
            _ => None,
        };
        neighbour
            .and_then(|sector| level.sector(sector))
            .map_or(height, |sector| choose(height, sector.floor_height))
    })
}

#[cfg(test)]
mod tests;
