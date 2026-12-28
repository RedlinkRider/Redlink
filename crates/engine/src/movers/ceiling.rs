//! Classic ceiling movement, crushers and stopping them by tag.

use super::door::{occupant_fits, set_ceiling};
use super::new_surface::{NewSurface, Plane};
use super::occupants::{
    MoverOccupant, crusher_damage_due, damage_crushed_occupants,
    has_crushed_occupants,
};
use super::{SectorMovers, UseOutcome, stone_move_tic, target_sectors};
use crate::clock::SimulationRate;
use crate::level::{CeilingDirection, RuntimeLevel, RuntimeSectorId};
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
    Once { slows: bool, crushing: bool, on_arrival: Option<NewSurface> },
    /// Turns around at `top` and `bottom`.
    Crusher { action: CrusherAction, top: f64, bottom: f64 },
}

impl SectorMovers {
    pub(crate) fn run_ceiling_action(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: CeilingAction,
    ) -> UseOutcome {
        let Some(source) = level.line(line) else {
            return UseOutcome::NoEffect { line };
        };
        let (tag, front) = (source.tag, source.front);
        let sectors = target_sectors(level, source);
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
        let mut count = 0;
        if matches!(action, CeilingAction::Crush(_)) {
            let restarted = self.restart_stopped_ceilings(tag);
            // Only Boom counts a restart as something the line did.
            if !level.profile().uses_up_idle_triggers() {
                count += restarted;
            }
        }
        for id in sectors {
            if self.ceiling_slot_available(level, id)
                && let Some(mover) =
                    CeilingMover::start(level, id, front, action)
            {
                self.ceilings.insert(id, mover);
                count += 1;
            }
        }
        // QUIRK: a switch lowers the floor only when it raised no ceiling,
        // though it is meant to do both. Source: `P_UseSpecialLine`.
        let lowers_floor = match action {
            CeilingAction::RaiseAndLowerFloor => true,
            CeilingAction::RaiseOrLowerFloor => count == 0,
            _ => false,
        };
        if lowers_floor {
            let lower = FloorAction::lower(FloorTarget::LowestFloor);
            let floors = self.start_tagged_floors(level, line, lower);
            if count == 0 {
                return UseOutcome::FloorsStarted { line, count: floors }
                    .unless_none();
            }
        }
        UseOutcome::CeilingsStarted { line, count }.unless_none()
    }

    /// Lets every stopped ceiling tagged `tag` go on the way it went, and
    /// returns how many there were. Source: `P_ActivateInStasisCeiling`.
    fn restart_stopped_ceilings(&mut self, tag: i32) -> usize {
        self.ceilings
            .values_mut()
            .filter(|mover| mover.tag == tag && mover.stopped)
            .map(|mover| mover.stopped = false)
            .count()
    }
}

impl CeilingMover {
    /// Which way it goes, unless it is stopped.
    pub(super) fn direction(&self) -> Option<CeilingDirection> {
        let direction = if self.going_up {
            CeilingDirection::Up
        } else {
            CeilingDirection::Down
        };
        (!self.stopped).then_some(direction)
    }

    /// `front` is the sector in front of the activating line, for actions
    /// that copy it.
    fn start(
        level: &RuntimeLevel,
        id: RuntimeSectorId,
        front: Option<RuntimeSectorId>,
        action: CeilingAction,
    ) -> Option<Self> {
        let sector = level.sector(id)?;
        let tag = sector.tag;
        let ceiling = sector.ceiling_height;
        let bottom = sector.floor_height + CRUSHER_CLEARANCE;
        let once = |movement: CeilingMove| {
            let destination = ceiling_destination(level, id, movement)?;
            let target = match movement.target {
                CeilingTarget::HighestFloor | CeilingTarget::Floor => {
                    Plane::Floor
                }
                _ => Plane::Ceiling,
            };
            let on_arrival = movement.change.and_then(|change| {
                let target = (target, destination);
                NewSurface::find(
                    level,
                    id,
                    Plane::Ceiling,
                    target,
                    front,
                    change,
                )
            });
            Some(Self {
                tag,
                motion: Motion::Once {
                    slows: movement.slows,
                    crushing: movement.crushing,
                    on_arrival,
                },
                destination,
                speed: movement.speed,
                stopped: false,
                going_up: movement.direction == PlaneDirection::Up,
                damage_tic_remainder: 0.0,
            })
        };
        match action {
            CeilingAction::Move(movement) => once(movement),
            CeilingAction::RaiseAndLowerFloor
            | CeilingAction::RaiseOrLowerFloor => {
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
        let (slows, crushes) = match self.motion {
            Motion::Once { slows, crushing, .. } => (slows, crushing),
            Motion::Crusher { action, .. } => (action.slows, true),
        };
        let step = self.speed * rate.step_seconds();
        let attempted =
            if self.going_up { current + step } else { current - step };
        let arrived = self.reaches(destination, attempted);
        let next = if arrived { destination } else { attempted };
        set_ceiling(level, id, next);
        let does_not_fit =
            next < current && !occupant_fits(level, id, occupant.as_deref());
        let squeezed = crushes
            && next < current
            && has_crushed_occupants(level, id, occupant.as_deref());
        if squeezed && slows {
            self.speed = SQUEEZING_SPEED;
        }
        if squeezed && crusher_damage_due(&mut self.damage_tic_remainder, rate)
        {
            damage_crushed_occupants(level, id, occupant);
        }
        // A ceiling that is no crusher ends where the body still fits, even
        // when it damages it on the way.
        if does_not_fit && !crusher && (arrived || !crushes) {
            set_ceiling(level, id, current);
            if !arrived && slows {
                self.speed = SQUEEZING_SPEED;
            }
        }
        let sound = match self.motion {
            Motion::Crusher { action, .. } => action.sound,
            Motion::Once { .. } => CrusherSound::Grinding,
        };
        match sound {
            CrusherSound::Grinding if stone_move_tic(level) => {
                level.emit_sector_sound(id, SoundEffect::StoneMove);
            }
            CrusherSound::AtTurns if arrived => {
                level.emit_sector_sound(id, SoundEffect::PlatformStop);
            }
            _ => {}
        }
        if arrived
            && let Motion::Once { on_arrival: Some(surface), .. } = self.motion
        {
            surface.apply(level, id, Plane::Ceiling);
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
}

/// The height `movement` takes the ceiling of sector `id` to.
fn ceiling_destination(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    movement: CeilingMove,
) -> Option<f64> {
    let sector = level.sector(id)?;
    let current = sector.ceiling_height;
    let rising = movement.direction == PlaneDirection::Up;
    let ceilings = || level.neighbours(id).map(|other| other.ceiling_height);
    let away = |units: u16| {
        let distance = f64::from(units);
        if rising { current + distance } else { current - distance }
    };
    Some(match movement.target {
        CeilingTarget::HighestCeiling => {
            ceilings().reduce(f64::max).unwrap_or(current)
        }
        CeilingTarget::LowestCeiling => {
            ceilings().reduce(f64::min).unwrap_or(current)
        }
        CeilingTarget::NextCeiling if rising => ceilings()
            .filter(|&height| height > current)
            .reduce(f64::min)
            .unwrap_or(current),
        CeilingTarget::NextCeiling => ceilings()
            .filter(|&height| height < current)
            .reduce(f64::max)
            .unwrap_or(current),
        CeilingTarget::HighestFloor => level
            .neighbours(id)
            .map(|other| other.floor_height)
            .reduce(f64::max)
            .unwrap_or(sector.floor_height),
        CeilingTarget::UpperTexture => away(sector.upper_texture_height?),
        CeilingTarget::By { units } => away(units),
        CeilingTarget::Floor => sector.floor_height,
        CeilingTarget::AboveFloor => sector.floor_height + CRUSHER_CLEARANCE,
    })
}
