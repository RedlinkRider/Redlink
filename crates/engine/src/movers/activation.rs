//! Eligibility, typed action dispatch, and feedback after activation.

use redlink_definitions::SoundEffect;
use std::ops::ControlFlow;

use super::SectorMovers;
use super::new_surface::change_floors;
use super::use_line::{UseTarget, find_use_targets};
use crate::level::{LineCrossing, RuntimeLevel, RuntimeSectorId};
use crate::player::PlayerBody;
use crate::specials::{
    Activation, ActiveDoorUse, DoorAction, ExitKind, KeyLock, LineAction,
    LineActivator, LineSpecial, PlatformAction, SectorTarget, Trigger,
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
    /// An action applied to the floor surfaces of `count` tagged sectors,
    /// which it leaves alone where it finds nothing to copy.
    FloorsChanged {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of tagged sectors.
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
    /// Elevators started in `count` tagged sectors.
    ElevatorsStarted {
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
    /// An action stopped `count` platforms or crushers.
    MoversStopped {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement stopped.
        count: usize,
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
            | Self::FloorsChanged { line, count: 0 }
            | Self::CeilingsStarted { line, count: 0 }
            | Self::PlatformsStarted { line, count: 0 }
            | Self::ElevatorsStarted { line, count: 0 } => {
                Self::NoEffect { line }
            }
            started => started,
        }
    }

    /// Whether the action did something, which presses a switch and uses up
    /// a once-only line.
    const fn did_something(self) -> bool {
        matches!(
            self,
            Self::DoorStarted { .. }
                | Self::DoorReversed { .. }
                | Self::DoorsStarted { .. }
                | Self::FloorsStarted { .. }
                | Self::FloorsChanged { .. }
                | Self::CeilingsStarted { .. }
                | Self::PlatformsStarted { .. }
                | Self::ElevatorsStarted { .. }
                | Self::MoversStopped { .. }
                | Self::LightActionTriggered { .. }
                | Self::ExitRequested { .. }
        )
    }
}

impl SectorMovers {
    /// Performs the player's use action against the lines ahead. Several can
    /// act when a line passes the use on; the outcome is then the first that
    /// did something, or else that of the nearest line.
    pub(crate) fn use_line(
        &mut self,
        level: &mut RuntimeLevel,
        body: &mut PlayerBody,
    ) -> UseOutcome {
        let mut result = UseOutcome::Nothing;
        for target in find_use_targets(level, body) {
            let outcome = match target {
                UseTarget::Blocked { line } => {
                    level.emit_player_sound(SoundEffect::NoWay);
                    UseOutcome::Blocked { line }
                }
                UseTarget::Special { line, front_side } => {
                    self.activate_use(level, line, front_side, body)
                }
            };
            if result == UseOutcome::Nothing
                || (outcome.did_something() && !result.did_something())
            {
                result = outcome;
            }
        }
        result
    }

    /// Performs the player's use action on `line` from its front side,
    /// wherever the player stands.
    pub(crate) fn use_line_from_front(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        body: &mut PlayerBody,
    ) -> UseOutcome {
        self.activate_use(level, line, true, body)
    }

    pub(super) fn activate_use(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        front_side: bool,
        body: &mut PlayerBody,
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
        if let Some(lock) = refusing_lock(special, Some(body)) {
            level.emit_player_sound(SoundEffect::Grunt);
            self.refused_lock = Some(lock);
            return UseOutcome::Locked { line, lock };
        }
        let outcome = self.run_action(level, line, special);
        self.finish_use(level, line, trigger, outcome);
        outcome
    }

    /// Uses `line` as a monster that walked into it, which its trigger
    /// allows.
    pub(super) fn use_line_by_monster(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
    ) {
        let Some(special) = level.line(line).map(|line| line.special) else {
            return;
        };
        let Some(trigger) = special.trigger else { return };
        if let LineAction::Door(DoorAction {
            reuse: ActiveDoorUse::Reverse,
            ..
        }) = special.action
        {
            self.open_door_for_monster(level, line);
        } else {
            let outcome = self.run_action(level, line, special);
            self.finish_use(level, line, trigger, outcome);
        }
    }

    /// Runs a special struck by a hitscan attack of the player with `shooter`'s
    /// keys, or of a monster. The caller resolves the trace and supplies the
    /// impacted linedef.
    pub(crate) fn shoot_line(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        shooter: Option<&PlayerBody>,
    ) -> bool {
        let Some((special, trigger)) =
            self.accepted_trigger(level, line, Activation::Gun, shooter)
        else {
            return false;
        };
        let outcome = self.run_action(level, line, special);
        // Classic impacts change the switch whether or not a mover started.
        if !outcome.did_something() && !level.profile().uses_up_idle_triggers()
        {
            return true;
        }
        if !trigger.repeatable {
            level.clear_line_special(line);
        }
        if self.press_switch(level, line, trigger) {
            emit_switch_sound(level, line, SoundEffect::Switch);
        }
        true
    }

    /// The special of `line` and its trigger, when `activation` by the player
    /// with `activator`'s keys, or by a monster, sets it off. A missing key
    /// is remembered for the player's message.
    fn accepted_trigger(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        activation: Activation,
        activator: Option<&PlayerBody>,
    ) -> Option<(LineSpecial, Trigger)> {
        let line = level.line(line)?;
        let special = line.special;
        let by = match activator {
            Some(_) => LineActivator::Player,
            None => LineActivator::Monster,
        };
        let trigger = special.trigger.filter(|trigger| {
            trigger.fires(activation, by, line.has_secret_flag())
        })?;
        if let Some(lock) = refusing_lock(special, activator) {
            level.emit_player_sound(SoundEffect::Grunt);
            self.refused_lock = Some(lock);
            return None;
        }
        Some((special, trigger))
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
        self.cross_line_by(level, crossing, Some(body));
        if self.exit.is_some() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    /// Runs the walk-over action that the player with `walker`'s keys, or a
    /// monster, triggers at a crossing.
    pub(crate) fn cross_line_by(
        &mut self,
        level: &mut RuntimeLevel,
        crossing: LineCrossing,
        walker: Option<&PlayerBody>,
    ) {
        let line = crossing.line;
        let Some((special, trigger)) =
            self.accepted_trigger(level, line, Activation::Walk, walker)
        else {
            return;
        };
        let outcome = self.run_action(level, line, special);
        // Classic one-shot walking lines clear even when no mover can start.
        if !trigger.repeatable
            && (outcome.did_something()
                || level.profile().uses_up_idle_triggers())
        {
            level.clear_line_special(line);
        }
    }

    fn run_action(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        special: LineSpecial,
    ) -> UseOutcome {
        match special.action {
            LineAction::Floor(action) => {
                let count = self.start_tagged_floors(level, line, action);
                UseOutcome::FloorsStarted { line, count }.unless_none()
            }
            LineAction::ChangeFloor(model) => {
                let count = change_floors(level, line, model);
                UseOutcome::FloorsChanged { line, count }.unless_none()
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
                let count = self.stop_tagged_platforms(level, line);
                UseOutcome::MoversStopped { line, count }
            }
            // QUIRK: a toggle counts as done without a sector to move, as in
            // EV_DoPlat.
            LineAction::Platform(action @ PlatformAction::Toggle) => {
                let count = self.start_platforms(level, line, action);
                UseOutcome::PlatformsStarted { line, count }
            }
            LineAction::Platform(action) => {
                let count = self.start_platforms(level, line, action);
                UseOutcome::PlatformsStarted { line, count }.unless_none()
            }
            LineAction::Elevator(target) => {
                let count = self.start_elevators(level, line, target);
                UseOutcome::ElevatorsStarted { line, count }.unless_none()
            }
            LineAction::Light(action) => {
                self.apply_light(level, line, action);
                UseOutcome::LightActionTriggered { line }
            }
            LineAction::Exit(kind) => {
                self.exit.get_or_insert(kind);
                UseOutcome::ExitRequested { line, kind }
            }
            LineAction::Door(door) => match door.target {
                SectorTarget::BackSector => {
                    self.use_manual_door(level, line, door)
                }
                SectorTarget::Tagged => {
                    self.start_tagged_doors(level, line, door)
                }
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
        let started = outcome.did_something();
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

/// The lock on `special` that the player with `activator`'s keys, or a
/// monster, does not open. Source: Boom's `P_CanUnlockGenDoor`.
fn refusing_lock(
    special: LineSpecial,
    activator: Option<&PlayerBody>,
) -> Option<KeyLock> {
    let LineAction::Door(door) = special.action else { return None };
    door.lock
        .filter(|&lock| !activator.is_some_and(|body| body.has_keys_for(lock)))
}

/// Teleports the player across a teleport line. A successful teleport stops
/// the current movement update.
fn teleport_player(
    level: &mut RuntimeLevel,
    body: &mut PlayerBody,
    crossing: LineCrossing,
) -> ControlFlow<()> {
    let Some((trigger, tag)) = level.line(crossing.line).and_then(|line| {
        let trigger = line.special.trigger?;
        let walked = Activation::Walk;
        let secret = line.has_secret_flag();
        trigger
            .fires(walked, LineActivator::Player, secret)
            .then_some((trigger, line.tag))
    }) else {
        return ControlFlow::Continue(());
    };
    let from = (body.position(), body.feet_z());
    let arrived = crossing.from_front
        && level.teleport_destination(tag).is_some_and(|destination| {
            level.telefrag_at(destination.position);
            body.teleport_to(
                level,
                destination.position,
                destination.angle_degrees,
            )
        });
    if !trigger.repeatable
        && (arrived || level.profile().uses_up_idle_triggers())
    {
        level.clear_line_special(crossing.line);
    }
    if !arrived {
        return ControlFlow::Continue(());
    }
    level.spawn_teleport_fogs(
        from,
        (body.position(), body.feet_z()),
        body.yaw_radians().to_degrees(),
    );
    ControlFlow::Break(())
}
