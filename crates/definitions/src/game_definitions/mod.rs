//! The numbered tables of a game: its states, sprite names, and where each
//! class and weapon starts in them. DeHackEd patches use the same numbers.

use std::sync::LazyLock;

use crate::LumpName;
use crate::actors::{ActionFunction, ActorClass, WeaponType};

mod read;
#[cfg(test)]
mod tests;

/// The number of a state, as in DeHackEd's `Frame` blocks and the original's
/// `statenum_t`. See the [example](GameDefinitions).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct StateId(pub u32);

impl StateId {
    /// No state: an actor or a flash that gets here is gone. Source:
    /// `S_NULL`.
    pub const NULL: Self = Self(0);
    /// Turns off the light of a muzzle flash and ends it. Source:
    /// `S_LIGHTDONE`.
    pub const LIGHT_DONE: Self = Self(1);
    /// The arch-vile's healing after it raises a corpse. Source:
    /// `S_VILE_HEAL1`.
    pub const VILE_HEAL: Self = Self(266);
    /// The boss brain's explosions. Source: `S_BRAINEXPLODE1`.
    pub const BRAIN_EXPLODE: Self = Self(799);
    /// The gibs a corpse becomes when a moving sector crushes it. Source:
    /// `S_GIBS`.
    pub const GIBS: Self = Self(895);
}

/// The number of a sprite name, as in DeHackEd's `Sprite number`. See the
/// [example](GameDefinitions).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SpriteId(pub u32);

/// One state: a frame shown for some tics, and what it does. Source:
/// `state_t`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct State {
    /// The sprite it shows.
    pub sprite: SpriteId,
    /// The frame of the sprite; 0 is the letter `A`.
    pub frame: u8,
    /// Full brightness, ignoring sector light.
    pub bright: bool,
    /// Lasts half as long with fast monsters, as on Nightmare.
    pub fast: bool,
    /// Duration in tics; `-1` lasts forever.
    pub tics: i32,
    /// Runs on entering the state.
    pub action: Option<ActionFunction>,
    /// The state that follows.
    pub next: StateId,
}

/// The first state of each thing an actor can do; [`StateId::NULL`] where it
/// has no such behavior. Source: the states of `mobjinfo_t`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FirstStates {
    /// Initial state.
    pub spawn: StateId,
    /// Pursuit.
    pub see: StateId,
    /// Close-range attack.
    pub melee: StateId,
    /// Ranged attack.
    pub missile: StateId,
    /// Reaction to damage.
    pub pain: StateId,
    /// Normal death.
    pub death: StateId,
    /// Death from extreme damage.
    pub xdeath: StateId,
    /// Rising from a corpse.
    pub raise: StateId,
}

/// The first state of each thing a weapon can do in the player's view.
/// Source: the states of `weaponinfo_t`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WeaponFirstStates {
    /// Raise the newly selected weapon.
    pub select: StateId,
    /// Lower the outgoing weapon.
    pub deselect: StateId,
    /// Wait for input between attacks.
    pub ready: StateId,
    /// Run one attack.
    pub fire: StateId,
    /// The muzzle flash; [`StateId::NULL`] for none.
    pub flash: StateId,
}

/// The numbered tables of a game.
///
/// ```
/// use redlink_definitions::actors::{ActionFunction, ActorClass};
/// use redlink_definitions::{GameDefinitions, StateId};
///
/// let game = GameDefinitions::builtin();
/// let first = game.first_states(ActorClass::DoomImp);
/// let state = game.state(first.spawn).ok_or("no state")?;
/// assert_eq!(first.spawn, StateId(442));
/// assert_eq!(game.sprite(state.sprite), Some("TROO".parse()?));
/// assert_eq!((state.frame, state.tics), (0, 10));
/// assert_eq!(state.action, Some(ActionFunction::Look));
///
/// // The demon and the spectre go through the same states.
/// let demon = game.first_states(ActorClass::Demon);
/// assert_eq!(demon, game.first_states(ActorClass::Spectre));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GameDefinitions {
    states: Vec<State>,
    sprites: Vec<LumpName>,
    /// By class, in the order of [`ActorClass`].
    actors: Vec<FirstStates>,
    /// By weapon, in the order of [`WeaponType::ALL`].
    weapons: Vec<WeaponFirstStates>,
}

static BUILTIN: LazyLock<GameDefinitions> = LazyLock::new(read::builtin);

impl GameDefinitions {
    /// The original game's definitions, with the states Boom and MBF add.
    /// See the [example](Self).
    #[must_use]
    pub fn builtin() -> &'static Self {
        &BUILTIN
    }

    /// The state with this number, if there is one. See the [example](Self).
    #[must_use]
    pub fn state(&self, id: StateId) -> Option<&State> {
        self.states.get(usize::try_from(id.0).ok()?)
    }

    /// The four-letter name of a sprite, if there is one with this number.
    /// See the [example](Self).
    #[must_use]
    pub fn sprite(&self, id: SpriteId) -> Option<LumpName> {
        self.sprites.get(usize::try_from(id.0).ok()?).copied()
    }

    /// Where a class starts in the states. See the [example](Self).
    #[must_use]
    pub fn first_states(&self, class: ActorClass) -> FirstStates {
        self.actors.get(class as usize).copied().unwrap_or_default()
    }

    /// Where a weapon starts in the states.
    ///
    /// ```
    /// use redlink_definitions::actors::WeaponType;
    /// use redlink_definitions::{GameDefinitions, StateId};
    ///
    /// let game = GameDefinitions::builtin();
    /// assert_eq!(game.weapon_states(WeaponType::Fist).flash, StateId::NULL);
    /// ```
    #[must_use]
    pub fn weapon_states(&self, weapon: WeaponType) -> WeaponFirstStates {
        self.weapons.get(weapon as usize).copied().unwrap_or_default()
    }
}
