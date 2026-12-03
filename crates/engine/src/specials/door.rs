//! Vertical door movers acting on a sector ceiling.

use super::clock::SimulationRate;
use super::{DoorAction, DoorKind};
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::player::{PLAYER_HEIGHT, PlayerBody, check_position};

/// Opened doors stop this far below the lowest neighbouring ceiling.
const DOOR_LIP: f64 = 4.0;

/// Current motion of an active door.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoorPhase {
    Opening,
    /// Paused, with whole fixed steps remaining.
    Waiting {
        remaining_steps: u32,
    },
    Closing,
}

/// One active door. The sector ceiling is the only state it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Door {
    pub(crate) action: DoorAction,
    /// Ceiling height at which the door is fully open.
    pub(crate) open_height: f64,
    pub(crate) phase: DoorPhase,
}

/// Whether a door remains active after a step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DoorStatus {
    Active,
    Finished,
}

impl Door {
    /// Starts `action` on `sector`, or returns `None` when an opening door
    /// has no neighbouring sector to define its open height.
    pub(crate) fn start(
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
        action: DoorAction,
    ) -> Option<Self> {
        let current = level.sector(sector)?.ceiling_height;
        let (open_height, phase) = match action.kind {
            DoorKind::OpenWaitClose | DoorKind::OpenStay => (
                lowest_surrounding_ceiling(level, sector)? - DOOR_LIP,
                DoorPhase::Opening,
            ),
            // A close-wait-open door reopens to where it started.
            DoorKind::CloseWaitOpen => (current, DoorPhase::Closing),
            DoorKind::CloseStay => (
                lowest_surrounding_ceiling(level, sector)
                    .map_or(current, |height| height - DOOR_LIP),
                DoorPhase::Closing,
            ),
        };
        Some(Self { action, open_height, phase })
    }

    /// Advances one fixed step. `body` is the only occupant that can stop
    /// a closing door.
    pub(crate) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        sector: RuntimeSectorId,
        body: Option<&PlayerBody>,
        rate: SimulationRate,
    ) -> DoorStatus {
        let Some(state) = level.sector(sector) else {
            return DoorStatus::Finished;
        };
        let (floor, ceiling) = (state.floor_height, state.ceiling_height);
        let travel = self.action.speed * rate.step_seconds();
        match self.phase {
            DoorPhase::Opening => {
                // Like the classic mover, reaching past the destination
                // snaps to it, even when that is below the current height.
                let reached = ceiling + travel >= self.open_height;
                let next =
                    if reached { self.open_height } else { ceiling + travel };
                set_ceiling(level, sector, next);
                // A snap downwards is undone when it leaves an occupant no
                // room; the door still counts as arrived, as in the
                // classic mover.
                if next < ceiling
                    && body.is_some_and(|body| !body_fits(level, body))
                {
                    set_ceiling(level, sector, ceiling);
                }
                if !reached {
                    return DoorStatus::Active;
                }
                if self.action.kind == DoorKind::OpenWaitClose {
                    self.wait(rate);
                    DoorStatus::Active
                } else {
                    DoorStatus::Finished
                }
            }
            DoorPhase::Waiting { remaining_steps } => {
                let remaining_steps = remaining_steps.saturating_sub(1);
                self.phase = match (remaining_steps, self.action.kind) {
                    (0, DoorKind::CloseWaitOpen) => DoorPhase::Opening,
                    (0, _) => DoorPhase::Closing,
                    _ => DoorPhase::Waiting { remaining_steps },
                };
                DoorStatus::Active
            }
            DoorPhase::Closing => {
                let reached = ceiling - travel <= floor;
                let next = if reached { floor } else { ceiling - travel };
                set_ceiling(level, sector, next);
                if body.is_some_and(|body| !body_fits(level, body)) {
                    // Doors never crush. A closing-only door holds; any
                    // other door goes back up.
                    set_ceiling(level, sector, ceiling);
                    if self.action.kind != DoorKind::CloseStay {
                        self.phase = DoorPhase::Opening;
                    }
                    return DoorStatus::Active;
                }
                if !reached {
                    return DoorStatus::Active;
                }
                if self.action.kind == DoorKind::CloseWaitOpen {
                    self.wait(rate);
                    DoorStatus::Active
                } else {
                    DoorStatus::Finished
                }
            }
        }
    }

    fn wait(&mut self, rate: SimulationRate) {
        self.phase = DoorPhase::Waiting {
            remaining_steps: rate.steps_for(self.action.wait_seconds).max(1),
        };
    }

    /// Reverses the door, as a repeated manual use does.
    pub(crate) fn reverse(&mut self) {
        self.phase = match self.phase {
            DoorPhase::Closing => DoorPhase::Opening,
            DoorPhase::Opening | DoorPhase::Waiting { .. } => {
                DoorPhase::Closing
            }
        };
    }
}

pub(super) fn set_ceiling(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    height: f64,
) {
    if let Some(state) = level.sector_mut(sector) {
        state.ceiling_height = height;
    }
}

/// Whether the body still has standing room at its position.
///
/// Matches classic behavior for a non-crushing ceiling: an airborne body is
/// pushed down by the ceiling and only an opening lower than the body
/// height stops the mover.
pub(super) fn body_fits(level: &RuntimeLevel, body: &PlayerBody) -> bool {
    check_position(level, body.position())
        .is_none_or(|check| check.ceiling_z - check.floor_z >= PLAYER_HEIGHT)
}

/// Lowest ceiling among sectors sharing a two-sided line with `sector`.
///
/// A line with both sides in `sector` counts the sector itself, as in the
/// classic lookup.
pub(crate) fn lowest_surrounding_ceiling(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> Option<f64> {
    level
        .lines()
        .filter_map(|line| match (line.front, line.back) {
            (Some(front), Some(back)) if front == sector => Some(back),
            (Some(front), Some(back)) if back == sector => Some(front),
            _ => None,
        })
        .filter_map(|neighbour| level.sector(neighbour))
        .map(|neighbour| neighbour.ceiling_height)
        .reduce(f64::min)
}
