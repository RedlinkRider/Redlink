//! Eligibility, typed action dispatch, and feedback after activation.

use super::{
    Activation, LineAction, LineSpecial, SectorMovers, SectorTarget, Trigger,
    UseOutcome,
};
use crate::level::{LineCrossing, RuntimeLevel};

impl SectorMovers {
    pub(super) fn activate_use(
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
        let outcome = self.run_action(level, line, special, trigger.activation);
        self.finish_use(level, line, trigger, outcome);
        outcome
    }

    /// Runs a classic player walk-over action at an accepted crossing.
    pub fn cross_line(
        &mut self,
        level: &mut RuntimeLevel,
        crossing: LineCrossing,
    ) {
        let line = crossing.line;
        let Some(special) = level.line(line).map(|line| line.special) else {
            return;
        };
        let Some(trigger) = special
            .trigger
            .filter(|trigger| trigger.by_classic_player_crossing())
        else {
            return;
        };
        let LineAction::Door(door) = special.action else {
            return;
        };
        if door.target != SectorTarget::Tagged || door.lock.is_some() {
            return;
        }
        self.run_action(level, line, special, Activation::Walk);
        // Classic one-shot walking doors clear even when no mover can start.
        if !trigger.repeatable {
            level.clear_line_special(line);
        }
    }

    fn run_action(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        special: LineSpecial,
        activation: Activation,
    ) -> UseOutcome {
        let raw = special.raw;
        let LineAction::Door(door) = special.action else {
            return UseOutcome::Unsupported { line, special: raw };
        };
        if door.lock.is_some() {
            return UseOutcome::Locked { line };
        }
        match (activation, door.target) {
            (Activation::Manual, SectorTarget::BackSector) => {
                self.use_manual_door(level, line, door)
            }
            (Activation::Switch | Activation::Walk, SectorTarget::Tagged) => {
                self.start_tagged_doors(level, line, door)
            }
            _ => UseOutcome::Unsupported { line, special: raw },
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
        );
        if started && !trigger.repeatable {
            level.clear_line_special(line);
        }
        if started && trigger.activation == Activation::Switch {
            self.switches.press(line, trigger.repeatable, self.clock.rate());
        }
    }
}
