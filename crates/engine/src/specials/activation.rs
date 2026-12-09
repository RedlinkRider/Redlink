//! Eligibility, typed action dispatch, and feedback after activation.

use std::ops::ControlFlow;

use super::{
    Activation, LightAction, LineAction, LineActivator, LineSpecial,
    PlatformAction, SectorMovers, SectorTarget, Trigger, UseOutcome,
};
use crate::level::{LineCrossing, RuntimeLevel};
use crate::player::PlayerBody;

impl SectorMovers {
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
            return UseOutcome::Locked { line, lock };
        }
        let outcome = self.run_action(level, line, special, trigger.activation);
        self.finish_use(level, line, trigger, outcome);
        outcome
    }

    /// Runs a classic special struck by a hitscan attack. The caller
    /// resolves the trace and supplies the impacted linedef.
    pub fn shoot_line(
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
        self.switches.press(line, trigger.repeatable, self.clock.rate());
        true
    }

    /// Runs an accepted crossing with access to the moving player's body.
    /// Teleportation and a pending exit stop the current movement update.
    pub fn cross_player_line(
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
        if line.special.action != LineAction::Teleport {
            self.cross_line(level, crossing);
            return if self.exit.is_some() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            };
        }
        let Some(trigger) = line
            .special
            .trigger
            .filter(|trigger| trigger.by_classic_player_crossing())
        else {
            return ControlFlow::Continue(());
        };
        let destination = level.teleport_destination(line.tag);
        if !trigger.repeatable {
            level.clear_line_special(crossing.line);
        }
        let from = (body.position(), body.feet_z());
        if crossing.from_front
            && let Some(destination) = destination
        {
            level.telefrag_at(destination.position);
        }
        if crossing.from_front
            && let Some(destination) = destination
            && body.teleport_to(
                level,
                destination.position,
                destination.angle_degrees,
            )
        {
            level.spawn_teleport_fogs(
                from,
                (body.position(), body.feet_z()),
                body.yaw_radians().to_degrees(),
            );
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    /// Runs a classic player walk-over action at an accepted crossing.
    pub fn cross_line(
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
        let floors = match special.action {
            LineAction::Floor(action) => {
                Some(self.start_tagged_floors(level, line, action))
            }
            LineAction::Stairs(action) => {
                Some(self.start_stairs(level, line, action))
            }
            LineAction::Donut => Some(self.start_donuts(level, line)),
            _ => None,
        };
        if let Some(count) = floors {
            return if count == 0 {
                UseOutcome::NoEffect { line }
            } else {
                UseOutcome::FloorsStarted { line, count }
            };
        }
        if let LineAction::Light(action) = special.action {
            self.apply_light(level, line, action);
            return UseOutcome::LightActionTriggered { line };
        }
        if let LineAction::Ceiling(action) = special.action {
            return self.run_ceiling_action(level, line, action);
        }
        if let LineAction::Platform(action) = special.action {
            if action == PlatformAction::Stop {
                self.stop_tagged_platforms(level, line);
                return UseOutcome::NoEffect { line };
            }
            let count = self.start_tagged_platforms(level, line, action);
            return if count == 0 {
                UseOutcome::NoEffect { line }
            } else {
                UseOutcome::PlatformsStarted { line, count }
            };
        }
        if let LineAction::Exit(kind) = special.action {
            self.exit.get_or_insert(kind);
            return UseOutcome::ExitRequested { line, kind };
        }
        let raw = special.raw;
        let LineAction::Door(door) = special.action else {
            return UseOutcome::Unsupported { line, special: raw };
        };
        match (activation, door.target) {
            (Activation::Manual, SectorTarget::BackSector) => {
                self.use_manual_door(level, line, door)
            }
            (
                Activation::Switch | Activation::Walk | Activation::Gun,
                SectorTarget::Tagged,
            ) => self.start_tagged_doors(level, line, door),
            _ => UseOutcome::Unsupported { line, special: raw },
        }
    }

    fn apply_light(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: LightAction,
    ) {
        let Some(tag) = level.line(line).map(|line| line.tag) else {
            return;
        };
        let targets: Vec<_> = level.tagged_sectors(tag).collect();
        let mut brightest = 0;
        for id in targets {
            let Some(sector) = level.sector(id) else { continue };
            let current = sector.light_level;
            let value = match action {
                LightAction::Set(value) => i32::from(value),
                LightAction::BrightestNeighbour => {
                    // The original reuses the first positive result for
                    // the remaining tagged sectors.
                    if brightest == 0 {
                        brightest = super::light::neighbour_lights(level, id)
                            .fold(0, i32::max);
                    }
                    brightest
                }
                LightAction::DarkestNeighbour => {
                    super::light::neighbour_lights(level, id)
                        .fold(current, i32::min)
                }
                LightAction::StartSlowStrobe => {
                    if !self.doors.contains_key(&id)
                        && !self.floors.contains_key(&id)
                    {
                        self.lights.start_slow_strobe(
                            level,
                            id,
                            self.clock.rate(),
                        );
                    }
                    continue;
                }
            };
            if let Some(sector) = level.sector_mut(id) {
                sector.light_level = value;
            }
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
            self.switches.press(line, trigger.repeatable, self.clock.rate());
        }
    }
}
