//! What a level start writes to the log.

use std::collections::BTreeMap;

use tracing::{Level, debug, enabled, info};

use super::RuntimeLevel;
use crate::specials::LineAction;
use crate::things::{doom_monster_definition, doom_thing_appearance};

/// Editor numbers that mark a place and spawn nothing visible: player and
/// deathmatch starts and teleport destinations.
const PLACE_MARKERS: &[u16] = &[1, 2, 3, 4, 11, 14];

/// Numbers that have no effect, with how often the map has each.
#[derive(Debug, Default, PartialEq)]
struct WithoutEffect {
    /// Line specials the rules define and Redlink does not run yet.
    unfinished_lines: BTreeMap<i32, usize>,
    /// Line specials the rules do not define.
    lines: BTreeMap<i32, usize>,
    sectors: BTreeMap<i32, usize>,
    things: BTreeMap<u16, usize>,
}

impl RuntimeLevel {
    /// Logs the start of `map`: its rules and size, and at debug level what
    /// the rules leave without effect.
    pub(super) fn log_start(&self, map: &str) {
        info!(
            map,
            rules = ?self.profile().level,
            skill = ?self.skill(),
            lines = self.lines().len(),
            sectors = self.sectors().len(),
            things = self.things().len(),
            monsters = self.kill_totals().1,
            "level started"
        );
        if !enabled!(Level::DEBUG) {
            return;
        }
        let left_out =
            self.things().filter(|thing| !self.thing_spawned(thing.id)).count();
        debug!(
            things = left_out,
            "things left out for the skill, multiplayer or the game edition"
        );
        let found = self.without_effect();
        for (special, lines) in found.unfinished_lines {
            debug!(special, lines, "line special is not implemented yet");
        }
        for (special, lines) in found.lines {
            debug!(special, lines, "line special is not defined by the rules");
        }
        for (special, sectors) in found.sectors {
            debug!(
                special,
                sectors, "sector special is not defined by the rules"
            );
        }
        for (editor_number, things) in found.things {
            debug!(editor_number, things, "unknown things are not spawned");
        }
    }

    fn without_effect(&self) -> WithoutEffect {
        let mut found = WithoutEffect::default();
        for line in self.lines() {
            let numbers = match line.special.action {
                LineAction::Recognized(_) => &mut found.unfinished_lines,
                LineAction::Unknown => &mut found.lines,
                _ => continue,
            };
            *numbers.entry(line.special.raw).or_default() += 1;
        }
        for sector in self.sectors() {
            if !sector.special.recognized {
                *found.sectors.entry(sector.special.raw).or_default() += 1;
            }
        }
        for thing in self.things() {
            let number = thing.type_id;
            if !PLACE_MARKERS.contains(&number)
                && doom_thing_appearance(number).is_none()
                && doom_monster_definition(number).is_none()
            {
                *found.things.entry(number).or_default() += 1;
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
