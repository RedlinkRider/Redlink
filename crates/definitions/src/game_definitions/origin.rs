//! Which standard brought what is in the tables, so that a WAD made for an
//! older one gets no more than it had. Each standard's rows follow those of
//! the one before it.

use std::collections::HashSet;

use super::{
    ActorDefinition, GameDefinitions, SpriteId, State, StateArguments, StateId,
    read,
};
use crate::CompatibilityStandard;
use crate::actors::ActorClass;

/// `TNT1`, which draws nothing.
const NO_SPRITE: SpriteId = SpriteId(138);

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
        CompatibilityStandard::Mbf => {
            Some(Rows { states: 1076, things: 144, sprites: 144, sounds: 114 })
        }
        CompatibilityStandard::Mbf21 | CompatibilityStandard::Id24 => None,
    }
}

/// The last number that a patch may add. Source: the ID24 specification.
const LAST_FREE_NUMBER: u32 = i32::MAX.cast_unsigned();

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
        if standard.includes(CompatibilityStandard::Id24) {
            return Self::with_id24().clone();
        }
        let mut game = Self::builtin().clone();
        game.limit = Some(standard);
        if let Some(rows) = rows(standard) {
            game.states.truncate(rows.states);
            game.things.truncate(rows.things + 1);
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

    /// Whether patches can use numbers of states, things, sprites and sounds
    /// that the tables do not have, as MBF21's can. Source: DSDHacked.
    ///
    /// ```
    /// use redlink_definitions::{CompatibilityStandard, GameDefinitions, StateId};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// assert!(game.takes_new_numbers());
    /// let far = StateId(9_000);
    /// assert!(game.state(far).is_none());
    /// // Until a patch says more, it shows nothing and lasts forever.
    /// let state = game.state_or_new(far).ok_or("no state")?;
    /// assert_eq!((state.tics, state.next), (-1, far));
    /// game.replace_state(far, state);
    /// assert_eq!(game.state(far), Some(&state));
    ///
    /// // A thing has no properties, and no place in maps.
    /// let thing = game.thing_or_new(900).ok_or("no thing")?;
    /// assert_eq!((thing.health, thing.editor_number), (0, None));
    ///
    /// let mbf = GameDefinitions::builtin_for(CompatibilityStandard::Mbf);
    /// assert!(!mbf.takes_new_numbers());
    /// assert!(mbf.state_or_new(far).is_none());
    /// # Ok::<(), &'static str>(())
    /// ```
    #[must_use]
    pub fn takes_new_numbers(&self) -> bool {
        self.newest_standard().includes(CompatibilityStandard::Mbf21)
    }

    /// Whether patches [can use](Self::takes_new_numbers) `number` if no table
    /// has it. The numbers that ID24 writes as negative ones are not theirs to
    /// add: they belong to id Software, to shared standards and to ports.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// let game = GameDefinitions::builtin();
    /// assert!(game.takes_new_number(9_000));
    /// assert!(!game.takes_new_number((-9_000_i32).cast_unsigned()));
    /// ```
    #[must_use]
    pub fn takes_new_number(&self, number: u32) -> bool {
        number <= LAST_FREE_NUMBER && self.takes_new_numbers()
    }

    /// The state with this number, or how a [new one](Self::takes_new_numbers)
    /// starts out. `None` if there can be none.
    #[must_use]
    pub fn state_or_new(&self, id: StateId) -> Option<State> {
        let new = || State {
            sprite: NO_SPRITE,
            frame: 0,
            bright: false,
            fast: false,
            tics: -1,
            action: None,
            next: id,
            misc: [0; 2],
            arguments: StateArguments::default(),
            translucency: None,
        };
        let extends = self.takes_new_number(id.0);
        self.state(id).copied().or_else(|| extends.then(new))
    }

    /// The thing with this number, or how a [new one](Self::takes_new_numbers)
    /// starts out. `None` if there can be none, as for 0.
    #[must_use]
    pub fn thing_or_new(&self, number: u32) -> Option<ActorDefinition> {
        let extends = number > 0 && self.takes_new_number(number);
        let new = || ActorDefinition::empty(ActorClass::Thing(number));
        self.thing(number).copied().or_else(|| extends.then(new))
    }

    /// Adds the states that things, weapons and other states go to but that no
    /// patch describes. See the [example](Self::takes_new_numbers).
    pub fn add_missing_states(&mut self) {
        if !self.takes_new_numbers() {
            return;
        }
        let things = self.things.iter().flat_map(|(_, thing)| {
            let states = thing.states;
            [
                states.spawn,
                states.see,
                states.melee,
                states.missile,
                states.pain,
                states.death,
                states.xdeath,
                states.raise,
            ]
        });
        let weapons = self.weapons.iter().flat_map(|weapon| {
            let states = weapon.states;
            [
                states.select,
                states.deselect,
                states.ready,
                states.fire,
                states.flash,
            ]
        });
        let followers = self
            .states()
            .flat_map(|state| [Some(state.next), state.jump()])
            .flatten();
        let missing: HashSet<StateId> = things
            .chain(weapons)
            .chain(followers)
            .filter(|&id| self.state(id).is_none())
            .collect();
        for id in missing {
            if let Some(state) = self.state_or_new(id) {
                self.replace_state(id, state);
            }
        }
    }

    /// The newest standard whose content these definitions hold.
    /// See the [example](Self::builtin_for).
    #[must_use]
    pub fn newest_standard(&self) -> CompatibilityStandard {
        self.limit.unwrap_or(CompatibilityStandard::DEFAULT)
    }
}

#[cfg(test)]
mod tests;
