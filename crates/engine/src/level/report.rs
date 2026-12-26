//! What a level start writes to the log.

use std::collections::BTreeMap;

use redlink_definitions::is_boom_line_special;
use tracing::{Level, debug, enabled, info};

use super::RuntimeLevel;
use crate::specials::LineAction;
use crate::things::{doom_monster_definition, doom_thing_appearance};

/// Editor numbers that mark a place and spawn nothing visible: player and
/// deathmatch starts and teleport destinations.
const PLACE_MARKERS: &[u16] = &[1, 2, 3, 4, 11, 14];

/// Things that mark the point bodies are pushed away from or pulled to in
/// Boom. Source: `MT_PUSH` and `MT_PULL`.
pub(crate) const PUSH_POINT: u16 = 5001;
pub(crate) const PULL_POINT: u16 = 5002;
/// The place markers that Boom adds.
const BOOM_POINTS: &[u16] = &[PUSH_POINT, PULL_POINT];

/// Numbers that have no effect, with how often the map has each.
#[derive(Debug, Default, PartialEq)]
struct WithoutEffect {
    /// Boom's and MBF's line specials that Redlink does not run yet.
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
        let knows_boom = self.profile().has_generalized_specials();
        for line in self.lines() {
            let special = line.special;
            if special.action != LineAction::Unknown {
                continue;
            }
            let numbers = if knows_boom && is_boom_line_special(special.raw) {
                &mut found.unfinished_lines
            } else {
                &mut found.lines
            };
            *numbers.entry(special.raw).or_default() += 1;
        }
        for sector in self.sectors() {
            if !sector.special.recognized {
                *found.sectors.entry(sector.special.raw).or_default() += 1;
            }
        }
        for thing in self.things() {
            let number = thing.type_id;
            let marks_point = knows_boom && BOOM_POINTS.contains(&number);
            if !PLACE_MARKERS.contains(&number)
                && !marks_point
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
