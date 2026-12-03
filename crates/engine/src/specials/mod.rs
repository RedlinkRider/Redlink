//! Line specials, the sector movers they start, and sector light effects.
//!
//! Movers and lights advance in fixed steps at a configurable
//! [`SimulationRate`] while
//! the player body keeps elapsed-time integration. Presentation reads plane
//! heights interpolated between the last two steps, so motion is smooth at
//! any frame rate without making rendering part of the simulation.

mod action;
mod boom;
mod clock;
mod doom;
mod door;
mod light;
mod switch;
mod use_line;

use std::collections::{BTreeMap, BTreeSet};

use crate::compat::{CompatibilityProfile, GameFamily};
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::player::PlayerBody;
use clock::FixedStepClock;
use door::{Door, DoorStatus};
use light::SectorLights;
use redlink_resources::MapFormat;
use switch::Switches;
use use_line::{UseTarget, find_use_target};

pub use action::{
    ActionFamily, Activation, ActiveDoorUse, DoorAction, DoorKind, KeyColor,
    KeyItem, KeyLock, LightEffect, LineAction, LineSpecial, SectorDamage,
    SectorSpecial, SectorTarget, SuitProtection, TimedDoor, Trigger,
};
pub use clock::SimulationRate;
pub use door::DoorPhase;
pub use use_line::USE_RANGE;

/// Seconds in `count` classic 35 Hz tics.
fn tics(count: u32) -> f64 {
    f64::from(count) / 35.0
}

fn doom_rules(format: MapFormat, profile: CompatibilityProfile) -> bool {
    format == MapFormat::Doom && profile.game == GameFamily::Doom
}

/// Decode a line-special number under the map format and compatibility profile.
#[must_use]
pub fn decode_line_special(
    raw: i32,
    format: MapFormat,
    profile: CompatibilityProfile,
) -> LineSpecial {
    if raw == 0 {
        return LineSpecial::NONE;
    }
    if !doom_rules(format, profile) {
        return LineSpecial::unknown(raw);
    }
    if profile.has_generalized_specials() && boom::is_generalized_line(raw) {
        boom::line_special(raw)
    } else {
        doom::line_special(raw, profile)
    }
}

/// Decode a sector-special number under the map format and compatibility profile.
#[must_use]
pub fn decode_sector_special(
    raw: i32,
    format: MapFormat,
    profile: CompatibilityProfile,
) -> SectorSpecial {
    if raw == 0 {
        return SectorSpecial::NONE;
    }
    if !doom_rules(format, profile) {
        return SectorSpecial { raw, recognized: false, ..SectorSpecial::NONE };
    }
    if profile.has_generalized_specials() && raw >= 32 {
        boom::sector_special(raw)
    } else {
        doom::sector_special(raw)
    }
}

#[cfg(test)]
#[path = "tests/decode.rs"]
mod decode_tests;

/// Result of one use action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UseOutcome {
    /// No line lies within reach.
    Nothing,
    /// A wall or closed opening is in the way.
    Blocked { line: usize },
    /// A manual door started moving.
    DoorStarted { line: usize, sector: RuntimeSectorId },
    /// A manual door that was already moving changed course.
    DoorReversed { line: usize, sector: RuntimeSectorId },
    /// A switch started doors in `count` tagged sectors.
    DoorsStarted { line: usize, count: usize },
    /// The action applied but every target was busy, absent or unusable.
    NoEffect { line: usize },
    /// The special cannot be used from the back of its line.
    WrongSide { line: usize },
    /// The special fires on crossing or shooting, not on use.
    NotUseActivated { line: usize },
    /// The door needs a key, and keys are not implemented.
    Locked { line: usize },
    /// A manual door has no back sector or no neighbouring ceiling.
    InvalidDoor { line: usize },
    /// The special is defined but its action is not implemented.
    Unsupported { line: usize, special: i32 },
    /// The active compatibility profile does not define the special.
    Unknown { line: usize, special: i32 },
}

/// Sectors an implemented action can move, by sector index.
///
/// Render geometry must exist for every configuration these sectors can
/// reach, including spans that have zero height when the map loads; pass
/// this set to the renderer when building the map mesh.
#[must_use]
pub fn movable_sectors(level: &RuntimeLevel) -> BTreeSet<usize> {
    let mut moving = BTreeSet::new();
    for line in level.lines() {
        let (Some(trigger), LineAction::Door(door)) =
            (line.special.trigger, line.special.action)
        else {
            continue;
        };
        if door.lock.is_some() {
            continue;
        }
        match (trigger.activation, door.target) {
            (Activation::Manual, SectorTarget::BackSector) => {
                moving.extend(line.back.map(RuntimeSectorId::index));
            }
            (Activation::Switch, SectorTarget::Tagged) => moving.extend(
                level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
            ),
            _ => {}
        }
    }
    moving
}

/// Active sector movers for one level.
#[derive(Clone, Debug)]
pub struct SectorMovers {
    clock: FixedStepClock,
    doors: BTreeMap<RuntimeSectorId, Door>,
    lights: SectorLights,
    switches: Switches,
    /// Fixed steps taken since the level started.
    steps: u64,
    /// `[floor, ceiling]` for every sector before the latest step.
    previous_planes: Vec<[f64; 2]>,
}

impl SectorMovers {
    #[must_use]
    pub fn new(level: &RuntimeLevel, rate: SimulationRate) -> Self {
        Self {
            clock: FixedStepClock::new(rate),
            doors: BTreeMap::new(),
            lights: SectorLights::new(level, rate),
            switches: Switches::default(),
            steps: 0,
            previous_planes: level
                .sectors()
                .map(|sector| [sector.floor_height, sector.ceiling_height])
                .collect(),
        }
    }

    #[must_use]
    pub const fn rate(&self) -> SimulationRate {
        self.clock.rate()
    }

    /// Simulated time since the level started, in whole fixed steps.
    /// Classic texture animation is timed by it.
    #[must_use]
    pub fn level_seconds(&self) -> f64 {
        self.steps as f64 * self.clock.rate().step_seconds()
    }

    /// Whether a press has exchanged the switch texture of `line`, a
    /// linedef index. Repeatable switches change back after one second.
    #[must_use]
    pub fn switch_toggled(&self, line: usize) -> bool {
        self.switches.is_toggled(line)
    }

    /// Number of movers currently changing sector state.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.doors.len()
    }

    /// Phase of the door moving `sector`, if one is active.
    #[must_use]
    pub fn door_phase(&self, sector: RuntimeSectorId) -> Option<DoorPhase> {
        self.doors.get(&sector).map(|door| door.phase)
    }

    /// Performs the player's use action against the nearest line ahead.
    pub fn use_line(
        &mut self,
        level: &mut RuntimeLevel,
        body: &PlayerBody,
    ) -> UseOutcome {
        match find_use_target(level, body) {
            UseTarget::Nothing => UseOutcome::Nothing,
            UseTarget::Blocked { line } => UseOutcome::Blocked { line },
            UseTarget::Special { line, front_side } => {
                self.use_special(level, line, front_side)
            }
        }
    }

    fn use_special(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        front_side: bool,
    ) -> UseOutcome {
        let Some(special) = level.line(line).map(|line| line.special) else {
            return UseOutcome::Nothing;
        };
        let raw = special.raw;
        let Some(trigger) = special.trigger else {
            return match special.action {
                LineAction::Unknown => {
                    UseOutcome::Unknown { line, special: raw }
                }
                _ => UseOutcome::NotUseActivated { line },
            };
        };
        if !trigger.activation.by_use() || !trigger.players {
            return UseOutcome::NotUseActivated { line };
        }
        if !front_side {
            return UseOutcome::WrongSide { line };
        }
        let LineAction::Door(door) = special.action else {
            return UseOutcome::Unsupported { line, special: raw };
        };
        if door.lock.is_some() {
            return UseOutcome::Locked { line };
        }
        let outcome = match (trigger.activation, door.target) {
            (Activation::Manual, SectorTarget::BackSector) => {
                self.use_manual_door(level, line, door)
            }
            (Activation::Switch, SectorTarget::Tagged) => {
                self.start_tagged_doors(level, line, door)
            }
            _ => return UseOutcome::Unsupported { line, special: raw },
        };
        let activated = !matches!(
            outcome,
            UseOutcome::NoEffect { .. } | UseOutcome::InvalidDoor { .. }
        );
        if activated && !trigger.repeatable {
            level.clear_line_special(line);
        }
        // As in the original, only a switch whose action started something
        // changes its texture; manual doors have none to change.
        if activated && trigger.activation == Activation::Switch {
            self.switches.press(line, trigger.repeatable, self.clock.rate());
        }
        outcome
    }

    fn use_manual_door(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: DoorAction,
    ) -> UseOutcome {
        let Some(sector) = level.line(line).and_then(|line| line.back) else {
            return UseOutcome::InvalidDoor { line };
        };
        if let Some(door) = self.doors.get_mut(&sector) {
            match action.reuse {
                ActiveDoorUse::Reverse => door.reverse(),
                ActiveDoorUse::Restart => {
                    door.action = action;
                    door.phase = match action.kind {
                        DoorKind::OpenWaitClose | DoorKind::OpenStay => {
                            DoorPhase::Opening
                        }
                        DoorKind::CloseWaitOpen | DoorKind::CloseStay => {
                            DoorPhase::Closing
                        }
                    };
                }
                ActiveDoorUse::Ignore => return UseOutcome::NoEffect { line },
            }
            return UseOutcome::DoorReversed { line, sector };
        }
        let Some(door) = Door::start(level, sector, action) else {
            return UseOutcome::InvalidDoor { line };
        };
        self.doors.insert(sector, door);
        UseOutcome::DoorStarted { line, sector }
    }

    /// Starts `action` in every idle sector the line's tag selects.
    fn start_tagged_doors(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        action: DoorAction,
    ) -> UseOutcome {
        let tag = level.line(line).map_or(0, |line| line.tag);
        let mut count = 0;
        for sector in level.tagged_sectors(tag) {
            if self.doors.contains_key(&sector) {
                continue;
            }
            if let Some(door) = Door::start(level, sector, action) {
                self.doors.insert(sector, door);
                count += 1;
            }
        }
        if count == 0 {
            UseOutcome::NoEffect { line }
        } else {
            UseOutcome::DoorsStarted { line, count }
        }
    }

    /// Advances movers and light effects by the fixed steps that fit in
    /// `elapsed_seconds`.
    ///
    /// `body`, when present, is the occupant that stops closing doors.
    pub fn advance(
        &mut self,
        level: &mut RuntimeLevel,
        body: Option<&PlayerBody>,
        elapsed_seconds: f64,
    ) {
        let rate = self.clock.rate();
        for _ in 0..self.clock.advance(elapsed_seconds) {
            self.previous_planes.clear();
            self.previous_planes.extend(
                level
                    .sectors()
                    .map(|sector| [sector.floor_height, sector.ceiling_height]),
            );
            self.doors.retain(|&sector, door| {
                door.step(level, sector, body, rate) == DoorStatus::Active
            });
            self.lights.step(level, rate);
            self.switches.step();
            self.steps = self.steps.saturating_add(1);
        }
    }

    /// Writes `[floor, ceiling]` render heights for every sector, in sector
    /// order, interpolated between the last two fixed steps.
    pub fn interpolated_plane_heights(
        &self,
        level: &RuntimeLevel,
        out: &mut Vec<f32>,
    ) {
        let alpha = self.clock.alpha();
        out.clear();
        for (index, sector) in level.sectors().enumerate() {
            let previous = self
                .previous_planes
                .get(index)
                .copied()
                .unwrap_or([sector.floor_height, sector.ceiling_height]);
            for (from, to) in previous
                .into_iter()
                .zip([sector.floor_height, sector.ceiling_height])
            {
                out.push((from + (to - from) * alpha) as f32);
            }
        }
    }
}

#[cfg(test)]
mod tests;
