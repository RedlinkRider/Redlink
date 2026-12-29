//! Lines that a [`LineEffect`](ActionFunction::LineEffect) stands for: the
//! map's first one with a special and a tag of the state's choice, as in
//! `A_LineEffect`. A WAD's boss actions work the same way.

use super::{RuntimeLevel, RuntimeLine};
use crate::specials::{Activation, LineAction, decode_line_special};
use redlink_definitions::actors::ActionFunction;
use redlink_definitions::{BossAction, MapFormat};

/// The special and the tag of the line that a state acts as.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineEffect {
    pub(crate) raw: i32,
    pub(crate) tag: i32,
}

impl From<BossAction> for LineEffect {
    fn from(action: BossAction) -> Self {
        Self { raw: action.special.into(), tag: action.tag.into() }
    }
}

impl RuntimeLevel {
    /// Notes what the deaths of bosses start on the map named `map`. Logs and
    /// leaves out what the specification rules out: shots, teleports, locked
    /// doors, and tag 0 but for exits.
    pub(crate) fn set_boss_actions(
        &mut self,
        map: &str,
        actions: &[BossAction],
    ) {
        for &action in actions {
            let line = self.effect_line(action.into());
            if line.is_some_and(|line| can_be_boss_action(&line)) {
                self.boss_actions.push(action);
            } else {
                tracing::warn!(map, ?action, "a boss action cannot work");
            }
        }
    }

    /// The line `effect` stands for; `None` on a map without lines.
    pub(crate) fn effect_line(
        &self,
        effect: LineEffect,
    ) -> Option<RuntimeLine> {
        let format = self.map_format.unwrap_or(MapFormat::Doom);
        let special = decode_line_special(effect.raw, format, self.profile);
        let first = self.lines.first()?.clone();
        Some(RuntimeLine { special, tag: effect.tag, ..first })
    }

    /// The lines that any state of the definitions or boss action can act as.
    pub(crate) fn effect_lines(&self) -> impl Iterator<Item = RuntimeLine> {
        self.definitions()
            .states()
            .filter(|state| state.action == Some(ActionFunction::LineEffect))
            .filter_map(|state| {
                let [raw, tag] = state.misc;
                self.effect_line(LineEffect { raw, tag })
            })
            .chain(
                self.boss_actions
                    .iter()
                    .filter_map(|&action| self.effect_line(action.into())),
            )
    }

    /// Puts `line` in the place of the map's first one, which it returns.
    pub(crate) fn replace_first_line(
        &mut self,
        line: RuntimeLine,
    ) -> Option<RuntimeLine> {
        let first = self.lines.first_mut()?;
        Some(std::mem::replace(first, line))
    }
}

impl RuntimeLine {
    /// Whether the player, without a key, can set it off by using or crossing
    /// it.
    pub(crate) fn works_by_itself(&self) -> bool {
        let set_off = self.special.trigger.is_some_and(|trigger| {
            let activation = trigger.activation;
            trigger.players
                && (activation.by_use() || activation == Activation::Walk)
        });
        let is_locked = matches!(
            self.special.action,
            LineAction::Door(door) if door.lock.is_some()
        );
        set_off && !is_locked
    }
}

fn can_be_boss_action(line: &RuntimeLine) -> bool {
    let has_target =
        line.tag != 0 || matches!(line.special.action, LineAction::Exit(_));
    line.works_by_itself()
        && has_target
        && !matches!(line.special.action, LineAction::Teleport(_))
}
