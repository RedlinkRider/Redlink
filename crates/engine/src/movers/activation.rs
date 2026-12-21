//! Eligibility, typed action dispatch, and feedback after activation.

use redlink_definitions::SoundEffect;
use std::ops::ControlFlow;

use super::SectorMovers;
use super::use_line::{UseTarget, find_use_target};
use crate::level::{LineCrossing, RuntimeLevel, RuntimeSectorId};
use crate::player::PlayerBody;
use crate::specials::{
    Activation, ExitKind, KeyLock, LineAction, LineActivator, LineSpecial,
    PlatformAction, SectorTarget, Trigger,
};

/// Result of one use action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UseOutcome {
    /// No line lies within reach.
    Nothing,
    /// A wall or closed opening is in the way.
    Blocked {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// A manual door started moving.
    DoorStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Sector containing the manual door.
        sector: RuntimeSectorId,
    },
    /// A manual door that was already moving changed course.
    DoorReversed {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Sector containing the manual door.
        sector: RuntimeSectorId,
    },
    /// A switch started doors in `count` tagged sectors.
    DoorsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// An action started floors in `count` tagged sectors.
    FloorsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// An action started ceilings in `count` tagged sectors.
    CeilingsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// A platform action started in `count` tagged sectors.
    PlatformsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// An eligible light action ran, including a switch with no targets.
    LightActionTriggered {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The level requested a normal or secret exit.
    ExitRequested {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Exit route requested by this switch.
        kind: ExitKind,
    },
    /// The action applied but every target was busy, absent or unusable.
    NoEffect {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The special cannot be used from the back of its line.
    WrongSide {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The special fires on crossing or shooting, not on use.
    NotUseActivated {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The player lacks a key required by this door.
    Locked {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Key requirement the player did not meet.
        lock: KeyLock,
    },
    /// A manual door has no back sector or no neighbouring ceiling.
    InvalidDoor {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The special is defined but its action is not implemented.
    Unsupported {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Original linedef special number.
        special: i32,
    },
    /// The active compatibility profile does not define the special.
    Unknown {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Original linedef special number.
        special: i32,
    },
}

impl UseOutcome {
    /// Itself, or [`Self::NoEffect`] when it started nothing in any sector.
    pub(super) const fn unless_none(self) -> Self {
        match self {
            Self::DoorsStarted { line, count: 0 }
            | Self::FloorsStarted { line, count: 0 }
            | Self::CeilingsStarted { line, count: 0 }
            | Self::PlatformsStarted { line, count: 0 } => {
                Self::NoEffect { line }
            }
            started => started,
        }
    }
}

impl SectorMovers {
    /// Performs the player's use action against the nearest line ahead.
    pub(crate) fn use_line(
        &mut self,
        level: &mut RuntimeLevel,
        body: &PlayerBody,
    ) -> UseOutcome {
        match find_use_target(level, body) {
            UseTarget::Nothing => UseOutcome::Nothing,
            UseTarget::Blocked { line } => {
                level.emit_player_sound(SoundEffect::NoWay);
                UseOutcome::Blocked { line }
            }
            UseTarget::Special { line, front_side } => {
                self.activate_use(level, line, front_side, body)
            }
        }
    }

    /// Performs the player's use action on `line` from its front side,
    /// wherever the player stands.
    pub(crate) fn use_line_from_front(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        body: &PlayerBody,
    ) -> UseOutcome {
        self.activate_use(level, line, true, body)
    }

    pub(super) fn activate_use(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        front_side: bool,
        body: &PlayerBody,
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
        if let LineAction::Door(door) = special.action
            && let Some(lock) = door.lock
            && !body.has_keys_for(lock)
        {
            level.emit_player_sound(SoundEffect::Grunt);
            return UseOutcome::Locked { line, lock };
        }
        let outcome = self.run_action(level, line, special, trigger.activation);
        self.finish_use(level, line, trigger, outcome);
        outcome
    }

    /// Runs a classic special struck by a hitscan attack. The caller
    /// resolves the trace and supplies the impacted linedef.
    pub(crate) fn shoot_line(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        shooter: LineActivator,
    ) -> bool {
        let Some(special) = level.line(line).map(|line| line.special) else {
            return false;
        };
        let Some(trigger) =
            special.trigger.filter(|trigger| trigger.by_classic_shot(shooter))
        else {
            return false;
        };
        self.run_action(level, line, special, Activation::Gun);
        // Classic impacts change the switch whether or not a mover started.
        if !trigger.repeatable {
            level.clear_line_special(line);
        }
        if self.press_switch(level, line, trigger) {
            emit_switch_sound(level, line, SoundEffect::Switch);
        }
        true
    }

    /// Exchanges the switch texture on the front side of `line` and returns
    /// whether it has one. Source: `P_ChangeSwitchTexture`.
    fn press_switch(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        trigger: Trigger,
    ) -> bool {
        let pressed = level.has_switch_texture(line);
        if pressed {
            self.switches.press(line, trigger.repeatable, self.clock.rate());
        }
        pressed
    }

    /// Runs an accepted crossing with access to the moving player's body.
    /// Teleportation and a pending exit stop the current movement update.
    pub(crate) fn cross_player_line(
        &mut self,
        level: &mut RuntimeLevel,
        body: &mut PlayerBody,
        crossing: LineCrossing,
    ) -> ControlFlow<()> {
        if self.exit.is_some() {
            return ControlFlow::Break(());
        }
        let Some(line) = level.line(crossing.line) else {
            return ControlFlow::Continue(());
        };
        if line.special.action == LineAction::Teleport {
            return teleport_player(level, body, crossing);
        }
        self.cross_line(level, crossing);
        if self.exit.is_some() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    /// Runs a classic player walk-over action at an accepted crossing.
    pub(crate) fn cross_line(
        &mut self,
        level: &mut RuntimeLevel,
        crossing: LineCrossing,
    ) {
        self.cross_line_by(level, crossing, LineActivator::Player);
    }

    /// Runs a classic walk-over action `walker` may trigger at a crossing.
    pub(super) fn cross_line_by(
        &mut self,
        level: &mut RuntimeLevel,
        crossing: LineCrossing,
        walker: LineActivator,
    ) {
        let line = crossing.line;
        let Some(special) = level.line(line).map(|line| line.special) else {
            return;
        };
        let Some(trigger) = special
            .trigger
            .filter(|trigger| trigger.by_classic_crossing(walker))
        else {
            return;
        };
        match special.action {
            LineAction::Door(door)
                if door.target == SectorTarget::Tagged
                    && door.lock.is_none() => {}
            LineAction::Light(_)
            | LineAction::Floor(_)
            | LineAction::Platform(_)
            | LineAction::Stairs(_)
            | LineAction::Ceiling(_)
            | LineAction::Exit(_) => {}
            _ => return,
        }
        self.run_action(level, line, special, Activation::Walk);
        // Classic one-shot walking doors clear even when no mover can start.
        if !trigger.repeatable {
            level.clear_line_special(line);
        }
    }

    fn run_action(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        special: LineSpecial,
        activation: Activation,
    ) -> UseOutcome {
        match special.action {
            LineAction::Floor(action) => {
                let count = self.start_tagged_floors(level, line, action);
                UseOutcome::FloorsStarted { line, count }.unless_none()
            }
            LineAction::Stairs(action) => {
                let count = self.start_stairs(level, line, action);
                UseOutcome::FloorsStarted { line, count }.unless_none()
            }
            LineAction::Donut => {
                let count = self.start_donuts(level, line);
                UseOutcome::FloorsStarted { line, count }.unless_none()
            }
            LineAction::Ceiling(action) => {
                self.run_ceiling_action(level, line, action)
            }
            LineAction::Platform(PlatformAction::Stop) => {
                self.stop_tagged_platforms(level, line);
                UseOutcome::NoEffect { line }
            }
            LineAction::Platform(action) => {
                let count = self.start_tagged_platforms(level, line, action);
                UseOutcome::PlatformsStarted { line, count }.unless_none()
            }
            LineAction::Light(action) => {
                self.apply_light(level, line, action);
                UseOutcome::LightActionTriggered { line }
            }
            LineAction::Exit(kind) => {
                self.exit.get_or_insert(kind);
                UseOutcome::ExitRequested { line, kind }
            }
            LineAction::Door(door) => match (activation, door.target) {
                (Activation::Manual, SectorTarget::BackSector) => {
                    self.use_manual_door(level, line, door)
                }
                (
                    Activation::Switch | Activation::Walk | Activation::Gun,
                    SectorTarget::Tagged,
                ) => self.start_tagged_doors(level, line, door),
                _ => UseOutcome::Unsupported { line, special: special.raw },
            },
            _ => UseOutcome::Unsupported { line, special: special.raw },
        }
    }

    fn finish_use(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        trigger: Trigger,
        outcome: UseOutcome,
    ) {
        let started = matches!(
            outcome,
            UseOutcome::DoorStarted { .. }
                | UseOutcome::DoorReversed { .. }
                | UseOutcome::DoorsStarted { .. }
                | UseOutcome::FloorsStarted { .. }
                | UseOutcome::CeilingsStarted { .. }
                | UseOutcome::PlatformsStarted { .. }
                | UseOutcome::LightActionTriggered { .. }
                | UseOutcome::ExitRequested { .. }
        );
        if started && !trigger.repeatable {
            level.clear_line_special(line);
        }
        if started && trigger.activation == Activation::Switch {
            let pressed = self.press_switch(level, line, trigger);
            // An exit sounds even without a switch texture.
            if matches!(outcome, UseOutcome::ExitRequested { .. }) {
                emit_switch_sound(level, line, SoundEffect::ExitSwitch);
            } else if pressed {
                emit_switch_sound(level, line, SoundEffect::Switch);
            }
        }
    }
}

pub(super) fn emit_switch_sound(
    level: &mut RuntimeLevel,
    line: usize,
    effect: SoundEffect,
) {
    if let Some(line) = level.line(line) {
        let point = crate::level::MapPoint {
            x: line.start.x.midpoint(line.end.x),
            y: line.start.y.midpoint(line.end.y),
        };
        level.emit_world_sound(effect, point);
    }
}

/// Teleports the player across a teleport line. A successful teleport stops
/// the current movement update.
fn teleport_player(
    level: &mut RuntimeLevel,
    body: &mut PlayerBody,
    crossing: LineCrossing,
) -> ControlFlow<()> {
    let Some((trigger, tag)) = level
        .line(crossing.line)
        .and_then(|line| Some((line.special.trigger?, line.tag)))
        .filter(|(trigger, _)| trigger.by_classic_player_crossing())
    else {
        return ControlFlow::Continue(());
    };
    let destination = level.teleport_destination(tag);
    if !trigger.repeatable {
        level.clear_line_special(crossing.line);
    }
    let Some(destination) = destination.filter(|_| crossing.from_front) else {
        return ControlFlow::Continue(());
    };
    let from = (body.position(), body.feet_z());
    level.telefrag_at(destination.position);
    if !body.teleport_to(level, destination.position, destination.angle_degrees)
    {
        return ControlFlow::Continue(());
    }
    level.spawn_teleport_fogs(
        from,
        (body.position(), body.feet_z()),
        body.yaw_radians().to_degrees(),
    );
    ControlFlow::Break(())
}
