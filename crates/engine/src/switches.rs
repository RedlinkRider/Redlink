//! Pressed state and sound of switch lines.
//!
//! A press exchanges the switch texture of a line. A repeatable switch
//! changes back after one second; a one-shot switch stays as it is. The
//! timing is a fact from id Software's released Doom source
//! (`p_switch.c`, GPL-2.0).

use std::collections::{BTreeMap, BTreeSet};

use redlink_definitions::SoundEffect;
use serde::{Deserialize, Serialize};

use crate::clock::SimulationRate;
use crate::level::{MapPoint, RuntimeLevel};

/// A repeatable switch shows its pressed texture for 35 tics.
const BUTTON_SECONDS: f64 = 1.0;

/// A pending change back to the texture shown before a press.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct Button {
    remaining_steps: u32,
    /// Whether the line was toggled before the press that started this.
    restore_toggled: bool,
}

/// Lines whose switch texture is exchanged, and pending changes back.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Switches {
    toggled: BTreeSet<usize>,
    buttons: BTreeMap<usize, Button>,
}

impl Switches {
    /// Whether `line` currently shows its other switch texture.
    pub(crate) fn is_toggled(&self, line: usize) -> bool {
        self.toggled.contains(&line)
    }

    /// Every line with a changed texture or a pending change.
    pub(crate) fn lines(&self) -> impl Iterator<Item = usize> + '_ {
        self.toggled.iter().chain(self.buttons.keys()).copied()
    }

    /// Exchanges the texture of `line`. A repeatable switch returns to
    /// the texture it showed before this press after one second; as in
    /// the original, a press during that second exchanges the texture
    /// again without starting a second timer.
    pub(crate) fn press(
        &mut self,
        line: usize,
        repeatable: bool,
        rate: SimulationRate,
    ) {
        let was_toggled = self.is_toggled(line);
        self.set(line, !was_toggled);
        if repeatable {
            self.buttons.entry(line).or_insert(Button {
                remaining_steps: rate.steps_for(BUTTON_SECONDS).max(1),
                restore_toggled: was_toggled,
            });
        }
    }

    /// Advances pending changes back by one fixed step.
    pub(crate) fn step(&mut self, mut on_reset: impl FnMut(usize)) {
        let mut expired = Vec::new();
        for (line, button) in &mut self.buttons {
            button.remaining_steps = button.remaining_steps.saturating_sub(1);
            if button.remaining_steps == 0 {
                expired.push((*line, button.restore_toggled));
            }
        }
        for (line, restore_toggled) in expired {
            self.buttons.remove(&line);
            self.set(line, restore_toggled);
            on_reset(line);
        }
    }

    fn set(&mut self, line: usize, toggled: bool) {
        if toggled {
            self.toggled.insert(line);
        } else {
            self.toggled.remove(&line);
        }
    }
}

/// Plays `effect` at the middle of `line`.
pub(crate) fn emit_switch_sound(
    level: &mut RuntimeLevel,
    line: usize,
    effect: SoundEffect,
) {
    if let Some(line) = level.line(line) {
        let point = MapPoint {
            x: line.start.x.midpoint(line.end.x),
            y: line.start.y.midpoint(line.end.y),
        };
        level.emit_world_sound(effect, point);
    }
}

#[cfg(test)]
mod tests;
