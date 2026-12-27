//! Lines that a [`LineEffect`](ActionFunction::LineEffect) stands for: the
//! map's first one with a special and a tag of the state's choice, as in
//! `A_LineEffect`.

use super::{RuntimeLevel, RuntimeLine};
use crate::specials::decode_line_special;
use redlink_definitions::MapFormat;
use redlink_definitions::actors::ActionFunction;

/// The special and the tag of the line that a state acts as.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineEffect {
    pub(crate) raw: i32,
    pub(crate) tag: i32,
}

impl RuntimeLevel {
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

    /// The lines that any state of the definitions can act as.
    pub(crate) fn effect_lines(&self) -> impl Iterator<Item = RuntimeLine> {
        self.definitions()
            .states()
            .filter(|state| state.action == Some(ActionFunction::LineEffect))
            .filter_map(|state| {
                let [raw, tag] = state.misc;
                self.effect_line(LineEffect { raw, tag })
            })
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
