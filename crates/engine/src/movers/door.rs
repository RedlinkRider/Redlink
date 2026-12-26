//! Vertical door movers acting on a sector ceiling.

use std::collections::BTreeMap;

use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

use super::occupants::{MoverOccupant, actors_fit_sector};
use super::{SectorMovers, UseOutcome};
use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::lights::light_partway;
use crate::specials::{
    ActiveDoorUse, DoorAction, DoorKind, LineAction, TimedDoor, doom,
};

/// Opened doors stop this far below the lowest neighbouring ceiling.
const DOOR_LIP: f64 = 4.0;

/// Current motion of an active door.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum DoorPhase {
    /// Move the ceiling upward toward the fully open height.
    Opening,
    /// Paused, with whole fixed steps remaining.
    Waiting {
        /// Whole fixed steps left in the open pause before closing.
        remaining_steps: u32,
    },
    /// Move the ceiling downward toward the floor.
    Closing,
    /// A sector's own door before its timer runs out, then opening or
    /// closing.
    Delayed {
        /// Whole fixed steps left before this scheduled door starts moving.
        remaining_steps: u32,
        /// Whether the scheduled motion begins by opening rather than closing.
        opens: bool,
    },
}

/// One active door. The sector ceiling is the only state it moves.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub(crate) struct Door {
    pub(crate) action: DoorAction,
    /// Ceiling height at which the door is fully open.
    pub(crate) open_height: f64,
    pub(crate) phase: DoorPhase,
    motion_announced: bool,
    /// The sectors that brighten as the door opens, or 0 for none.
    light_tag: i32,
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
        let open_height = match action.kind {
            DoorKind::OpenWaitClose | DoorKind::OpenStay => {
                lowest_surrounding_ceiling(level, sector)? - DOOR_LIP
            }
            // A close-wait-open door reopens to where it started.
            DoorKind::CloseWaitOpen => current,
            DoorKind::CloseStay => lowest_surrounding_ceiling(level, sector)
                .map_or(current, |height| height - DOOR_LIP),
        };
        Some(Self {
            action,
            open_height,
            phase: first_phase(action.kind),
            motion_announced: false,
            light_tag: 0,
        })
    }

    /// A door started through its own line, which also lights the sectors
    /// that the line's tag selects under rules that have such doors. Source:
    /// `EV_VerticalDoor` and `EV_DoGenDoor`.
    fn start_manual(
        level: &RuntimeLevel,
        line: usize,
        sector: RuntimeSectorId,
        action: DoorAction,
    ) -> Option<Self> {
        let light_tag = level
            .line(line)
            .filter(|_| level.profile().doors_light_tagged_sectors())
            .map_or(0, |line| line.tag);
        Some(Self { light_tag, ..Self::start(level, sector, action)? })
    }

    /// Schedules the door a sector special starts at level start, an
    /// open-wait-close door that first waits. Source:
    /// `P_SpawnDoorCloseIn30`, `P_SpawnDoorRaiseIn5Mins`.
    pub(crate) fn timed(
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
        timed: TimedDoor,
        action: DoorAction,
        rate: SimulationRate,
    ) -> Option<Self> {
        let (open_height, seconds, opens) = match timed {
            // Blocked while closing, it reopens to where it started.
            TimedDoor::CloseAfter30Seconds => {
                (level.sector(sector)?.ceiling_height, 30.0, false)
            }
            TimedDoor::RaiseAfter5Minutes => (
                lowest_surrounding_ceiling(level, sector)? - DOOR_LIP,
                300.0,
                true,
            ),
        };
        let remaining_steps = rate.steps_for(seconds).max(1);
        let phase = DoorPhase::Delayed { remaining_steps, opens };
        Some(Self {
            action,
            open_height,
            phase,
            motion_announced: false,
            light_tag: 0,
        })
    }

    /// Advances one fixed step. An occupant can stop a closing door.
    pub(crate) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        sector: RuntimeSectorId,
        occupant: Option<&impl MoverOccupant>,
        rate: SimulationRate,
    ) -> DoorStatus {
        let Some(state) = level.sector(sector) else {
            return DoorStatus::Finished;
        };
        let (floor, ceiling) = (state.floor_height, state.ceiling_height);
        let phase = self.phase;
        if !self.motion_announced {
            self.announce_motion(level, sector);
        }
        let status = match phase {
            DoorPhase::Opening => {
                self.open(level, sector, ceiling, occupant, rate)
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
            DoorPhase::Delayed { remaining_steps, opens } => {
                let remaining_steps = remaining_steps.saturating_sub(1);
                self.phase = match (remaining_steps, opens) {
                    (0, true) => DoorPhase::Opening,
                    (0, false) => DoorPhase::Closing,
                    _ => DoorPhase::Delayed { remaining_steps, opens },
                };
                DoorStatus::Active
            }
            DoorPhase::Closing => {
                self.close(level, sector, floor, ceiling, occupant, rate)
            }
        };
        if matches!(phase, DoorPhase::Opening | DoorPhase::Closing) {
            self.light_sectors(level, sector);
        }
        // A closing door that turns back up has announced its reopening
        // already, in `close`.
        if self.phase != phase
            && !(phase == DoorPhase::Closing
                && self.phase == DoorPhase::Opening)
        {
            self.motion_announced = false;
        }
        status
    }

    /// Lights the tagged sectors as far as the door is open.
    fn light_sectors(&self, level: &mut RuntimeLevel, sector: RuntimeSectorId) {
        if self.light_tag == 0 {
            return;
        }
        let Some(state) = level.sector(sector) else { return };
        let height = self.open_height - state.floor_height;
        if height != 0.0 {
            let open = (state.ceiling_height - state.floor_height) / height;
            light_partway(level, self.light_tag, open);
        }
    }

    fn announce_motion(
        &mut self,
        level: &mut RuntimeLevel,
        sector: RuntimeSectorId,
    ) {
        let blazing = self.action.speed >= doom::BLAZING_DOOR_SPEED;
        let effect = match (self.phase, blazing) {
            (DoorPhase::Opening, false) => SoundEffect::DoorOpen,
            (DoorPhase::Opening, true) => SoundEffect::BlazingDoorOpen,
            (DoorPhase::Closing, false) => SoundEffect::DoorClose,
            (DoorPhase::Closing, true) => SoundEffect::BlazingDoorClose,
            _ => return,
        };
        self.motion_announced = true;
        emit_door_sound(level, sector, effect);
    }

    /// Raises the ceiling from `ceiling` toward the open height.
    fn open(
        &mut self,
        level: &mut RuntimeLevel,
        sector: RuntimeSectorId,
        ceiling: f64,
        occupant: Option<&impl MoverOccupant>,
        rate: SimulationRate,
    ) -> DoorStatus {
        let travel = self.action.speed * rate.step_seconds();
        // Like the classic mover, reaching past the destination snaps to it,
        // even when that is below the current height.
        let reached = ceiling + travel >= self.open_height;
        let next = if reached { self.open_height } else { ceiling + travel };
        set_ceiling(level, sector, next);
        // QUIRK: a snap downwards is undone when it leaves an occupant no
        // room, but the door still counts as arrived, as in `T_MovePlane`.
        if next < ceiling && !occupant_fits(level, sector, occupant) {
            set_ceiling(level, sector, ceiling);
        }
        if !reached {
            return DoorStatus::Active;
        }
        self.arrive(DoorKind::OpenWaitClose, rate)
    }

    /// Lowers the ceiling from `ceiling` toward `floor`. Doors never crush:
    /// when an occupant has no room, a closing-only door holds and any other
    /// door goes back up.
    fn close(
        &mut self,
        level: &mut RuntimeLevel,
        sector: RuntimeSectorId,
        floor: f64,
        ceiling: f64,
        occupant: Option<&impl MoverOccupant>,
        rate: SimulationRate,
    ) -> DoorStatus {
        let travel = self.action.speed * rate.step_seconds();
        let reached = ceiling - travel <= floor;
        let next = if reached { floor } else { ceiling - travel };
        set_ceiling(level, sector, next);
        let blazing = self.action.speed >= doom::BLAZING_DOOR_SPEED;
        if !occupant_fits(level, sector, occupant) {
            set_ceiling(level, sector, ceiling);
            if self.action.kind != DoorKind::CloseStay {
                self.phase = DoorPhase::Opening;
                self.motion_announced = true;
                // QUIRK: a blocked blazing door reopens with the normal door
                // sound, as `T_VerticalDoor` plays it for every door kind.
                emit_door_sound(level, sector, SoundEffect::DoorOpen);
            }
            return DoorStatus::Active;
        }
        if !reached {
            return DoorStatus::Active;
        }
        if blazing && level.profile().blazing_doors_sound_twice() {
            // QUIRK: a blazing door sounds again as it shuts, as in
            // `T_VerticalDoor`. Not in Boom.
            emit_door_sound(level, sector, SoundEffect::BlazingDoorClose);
        }
        self.arrive(DoorKind::CloseWaitOpen, rate)
    }

    /// Ends a move: a door of kind `waits` waits, any other finishes.
    fn arrive(&mut self, waits: DoorKind, rate: SimulationRate) -> DoorStatus {
        if self.action.kind == waits {
            self.wait(rate);
            DoorStatus::Active
        } else {
            DoorStatus::Finished
        }
    }

    fn wait(&mut self, rate: SimulationRate) {
        self.phase = DoorPhase::Waiting {
            remaining_steps: rate.steps_for(self.action.wait_seconds).max(1),
        };
    }

    /// Reverses the door, as a repeated manual use does.
    pub(crate) fn reverse(&mut self) {
        self.motion_announced = false;
        self.phase = match self.phase {
            DoorPhase::Closing => DoorPhase::Opening,
            DoorPhase::Opening
            | DoorPhase::Waiting { .. }
            | DoorPhase::Delayed { .. } => DoorPhase::Closing,
        };
    }
}

/// The phase a door of `kind` starts in.
const fn first_phase(kind: DoorKind) -> DoorPhase {
    match kind {
        DoorKind::OpenWaitClose | DoorKind::OpenStay => DoorPhase::Opening,
        DoorKind::CloseWaitOpen | DoorKind::CloseStay => DoorPhase::Closing,
    }
}

/// The doors timed-door sector specials schedule at level start.
pub(super) fn timed_doors(
    level: &RuntimeLevel,
    rate: SimulationRate,
) -> BTreeMap<RuntimeSectorId, Door> {
    level
        .sectors()
        .enumerate()
        .filter_map(|(index, sector)| {
            let timed = sector.special.timed_door?;
            let id = level.sector_id(index)?;
            let action = doom::timed_door();
            Some((id, Door::timed(level, id, timed, action, rate)?))
        })
        .collect()
}

impl SectorMovers {
    pub(crate) fn use_manual_door(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: DoorAction,
    ) -> UseOutcome {
        let Some(sector) = level.line(line).and_then(|line| line.back) else {
            return UseOutcome::InvalidDoor { line };
        };
        if self.door_slot_conflicts(level, sector) {
            return UseOutcome::NoEffect { line };
        }
        if let Some(door) = self.doors.get_mut(&sector) {
            match action.reuse {
                ActiveDoorUse::Reverse => door.reverse(),
                ActiveDoorUse::Restart => {
                    door.action = action;
                    door.phase = first_phase(action.kind);
                    door.motion_announced = false;
                }
                ActiveDoorUse::Ignore => return UseOutcome::NoEffect { line },
            }
            return UseOutcome::DoorReversed { line, sector };
        }
        let Some(door) = Door::start_manual(level, line, sector, action) else {
            return UseOutcome::InvalidDoor { line };
        };
        self.doors.insert(sector, door);
        UseOutcome::DoorStarted { line, sector }
    }

    /// Opens the manual door of a line a monster walked into. Monsters never
    /// close doors: they reopen a closing door and leave any other active
    /// door alone.
    pub(crate) fn open_door_for_monster(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
    ) {
        let Some(source) = level.line(line) else { return };
        let (LineAction::Door(action), Some(sector)) =
            (source.special.action, source.back)
        else {
            return;
        };
        if let Some(door) = self.doors.get_mut(&sector) {
            if door.phase == DoorPhase::Closing {
                door.reverse();
            }
            return;
        }
        if self.door_slot_conflicts(level, sector) {
            return;
        }
        if let Some(door) = Door::start_manual(level, line, sector, action) {
            self.doors.insert(sector, door);
        }
    }

    /// Starts `action` in every idle sector the line's tag selects.
    pub(crate) fn start_tagged_doors(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: DoorAction,
    ) -> UseOutcome {
        let tag = level.line(line).map_or(0, |line| line.tag);
        let count = self.start_doors_by_tag(level, tag, action);
        UseOutcome::DoorsStarted { line, count }.unless_none()
    }

    /// Starts `action` in every idle sector tagged `tag`.
    pub(super) fn start_doors_by_tag(
        &mut self,
        level: &RuntimeLevel,
        tag: i32,
        action: DoorAction,
    ) -> usize {
        let mut count = 0;
        for sector in level.tagged_sectors(tag) {
            if !self.ceiling_slot_available(level, sector) {
                continue;
            }
            if let Some(mut door) = Door::start(level, sector, action) {
                // A tagged door that is already open opens without a sound.
                // Source: `EV_DoDoor`.
                door.motion_announced = door.phase == DoorPhase::Opening
                    && level.sector(sector).is_some_and(|state| {
                        state.ceiling_height == door.open_height
                    });
                self.doors.insert(sector, door);
                count += 1;
            }
        }
        count
    }
}

/// Plays a door sound at its sector's sound position.
fn emit_door_sound(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    effect: SoundEffect,
) {
    level.emit_sector_sound(sector, effect);
}

/// Moves a ceiling, crushing the corpses it comes down on.
pub(super) fn set_ceiling(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    height: f64,
) {
    let Some(state) = level.sector_mut(sector) else { return };
    let lowered = height < state.ceiling_height;
    state.ceiling_height = height;
    if lowered {
        level.crush_corpses(sector);
    }
}

/// Whether the occupant still has standing room at its position.
///
/// Matches classic behavior for a non-crushing ceiling: an airborne occupant is
/// pushed down by the ceiling and only an opening lower than the occupant's
/// standing height stops the mover.
pub(super) fn occupant_fits(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&impl MoverOccupant>,
) -> bool {
    actors_fit_sector(level, sector)
        && occupant.is_none_or(|occupant| {
            !occupant.is_alive()
                || occupant.opening(level).is_none_or(|opening| {
                    opening.ceiling_z - opening.floor_z
                        >= occupant.standing_height()
                })
        })
}

/// Lowest ceiling among the neighbours of `sector`.
///
/// A line with both sides in `sector` counts the sector itself, as in the
/// classic lookup.
pub(crate) fn lowest_surrounding_ceiling(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> Option<f64> {
    level
        .neighbours(sector)
        .map(|neighbour| neighbour.ceiling_height)
        .reduce(f64::min)
}
