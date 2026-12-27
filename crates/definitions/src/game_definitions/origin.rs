//! Which standard brought what is in the tables, so that a WAD made for an
//! older one gets no more than it had. Each standard's rows follow those of
//! the one before it.

use super::{GameDefinitions, read};
use crate::CompatibilityStandard;

/// How many rows of each table a standard has. Those of things count from 1,
/// the others from 0.
struct Rows {
    states: usize,
    things: usize,
    sprites: usize,
    sounds: usize,
}

/// Source: `NUMSTATES`, `NUMMOBJTYPES`, `NUMSPRITES` and `NUMSFX` of each.
const fn rows(standard: CompatibilityStandard) -> Option<Rows> {
    match standard {
        CompatibilityStandard::Vanilla => {
            Some(Rows { states: 967, things: 137, sprites: 138, sounds: 109 })
        }
        CompatibilityStandard::Boom => {
            Some(Rows { states: 968, things: 139, sprites: 139, sounds: 109 })
        }
        CompatibilityStandard::Mbf
        | CompatibilityStandard::Mbf21
        | CompatibilityStandard::Id24 => None,
    }
}

impl GameDefinitions {
    /// The [built-in definitions](Self::builtin) without what is newer than
    /// `standard`. Patches cannot bring it back.
    ///
    /// ```
    /// use redlink_definitions::{CompatibilityStandard, GameDefinitions, StateId};
    ///
    /// let doom = GameDefinitions::builtin_for(CompatibilityStandard::Vanilla);
    /// assert!(doom.state(StateId(966)).is_some());
    /// // A state of MBF's grenade.
    /// assert!(doom.state(StateId(968)).is_none());
    /// assert!(GameDefinitions::builtin().state(StateId(968)).is_some());
    /// ```
    #[must_use]
    pub fn builtin_for(standard: CompatibilityStandard) -> Self {
        let mut game = Self::builtin().clone();
        game.limit = Some(standard);
        if let Some(rows) = rows(standard) {
            game.states.truncate(rows.states);
            game.things.truncate(rows.things);
            game.sprites.truncate(rows.sprites);
            game.sounds.truncate(rows.sounds);
            game.map_things = read::map_things(&game.things);
        }
        game
    }

    /// The newest standard whose content these definitions hold.
    /// See the [example](Self::builtin_for).
    #[must_use]
    pub fn newest_standard(&self) -> CompatibilityStandard {
        self.limit.unwrap_or(CompatibilityStandard::NEWEST)
    }
}

#[cfg(test)]
mod tests;
