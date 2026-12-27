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

/// The flags of map things that came after Doom. Source: `MTF_NOTDM`,
/// `MTF_NOTCOOP` and `MTF_FRIEND`.
const THING_FLAGS: [(u32, CompatibilityStandard); 3] = [
    (0x20, CompatibilityStandard::Boom),
    (0x40, CompatibilityStandard::Boom),
    (0x80, CompatibilityStandard::Mbf),
];
/// Set by old editors that set every bit they did not know. It takes away all
/// newer flags. Source: `MTF_RESERVED` of MBF.
const RESERVED_THING_FLAG: u32 = 0x100;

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

    /// The `flags` of a map thing without those that are newer than these
    /// definitions, or that an old editor set by accident.
    ///
    /// ```
    /// use redlink_definitions::{CompatibilityStandard, GameDefinitions};
    ///
    /// // On all skills, and a friend.
    /// let friend = 0x87;
    /// assert_eq!(GameDefinitions::builtin().thing_flags(friend), 0x87);
    /// assert_eq!(GameDefinitions::builtin().thing_flags(friend | 0x100), 0x07);
    /// let boom = GameDefinitions::builtin_for(CompatibilityStandard::Boom);
    /// assert_eq!(boom.thing_flags(friend), 0x07);
    /// ```
    #[must_use]
    pub fn thing_flags(&self, flags: u32) -> u32 {
        let standard = self.newest_standard();
        let reserved = flags & RESERVED_THING_FLAG != 0;
        THING_FLAGS
            .iter()
            .filter(|(_, origin)| reserved || !standard.includes(*origin))
            .fold(flags & !RESERVED_THING_FLAG, |kept, (bit, _)| kept & !bit)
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
