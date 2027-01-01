//! The numbered tables of a game: its states, sprite names, and where each
//! class and weapon starts in them. DeHackEd patches use the same numbers.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

pub use actor::{
    ActorDefinition, ActorSounds, MiscDefinition, Respawning, SoundId,
    WeaponDefinition,
};

pub use ammunition::{AmmoDefinition, AmmoSource};
pub use arguments::StateArguments;
pub use cheat::Cheat;
pub use groups::ThingGroups;
pub use item::ItemPickup;
pub use names::NameTable;
pub(crate) use read::thing_number_by_name;
pub use weapon_choice::WeaponChoice;

use added_weapons::places;

use slots::Slots;

use crate::actors::{
    ActionFunction, ActorClass, AmmoType, StateLabel, WeaponType,
};
use crate::language::{GameMission, names_of};
use crate::{
    CompatibilityStandard, EpisodeList, LumpName, MapEntry, SoundEffect,
    common_string, par_seconds,
};

mod actor;
mod added_weapons;
mod ammunition;
mod arguments;
mod cheat;
mod groups;
mod item;
mod names;
mod origin;
mod read;
mod slots;
#[cfg(test)]
mod tests;
mod weapon_choice;

/// The number of a state, as in DeHackEd's `Frame` blocks and the original's
/// `statenum_t`. See the [example](GameDefinitions).
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    Deserialize,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
)]
pub struct StateId(pub u32);

impl StateId {
    /// No state: an actor or a flash that gets here is gone. Source:
    /// `S_NULL`.
    pub const NULL: Self = Self(0);
    /// Turns off the light of a muzzle flash and ends it. Source:
    /// `S_LIGHTDONE`.
    pub const LIGHT_DONE: Self = Self(1);
    /// The first firing state of the chaingun, whose flash depends on which
    /// of its states fires. Source: `S_CHAIN1`.
    pub const CHAINGUN_FIRE: Self = Self(52);
    /// The blood of a hit of 9 to 12 damage. Source: `S_BLOOD2`.
    pub const LESS_BLOOD: Self = Self(91);
    /// The blood of a hit below 9 damage. Source: `S_BLOOD3`.
    pub const LEAST_BLOOD: Self = Self(92);
    /// The puff of a punch, past the bright frames. Source: `S_PUFF3`.
    pub const PUNCH_PUFF: Self = Self(95);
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
    /// Where a weapon entering the state goes, in units of the 320 by 200
    /// screen from its top left; left where it is if the first is 0. For a
    /// thing, what some of MBF's [action functions](ActionFunction::Spawn)
    /// work with. Source: `misc1` and `misc2`, DeHackEd's `Unknown 1` and
    /// `Unknown 2`.
    pub misc: [i32; 2],
    /// What its action function takes, if that is one of MBF21's.
    pub arguments: StateArguments,
    /// The lump that says how it mixes with what is behind it. Source: ID24's
    /// `Tranmap`.
    pub translucency: Option<LumpName>,
}

impl State {
    /// The number of the state besides the next that its action function may go
    /// to, whether there is such a state or not.
    fn jump(&self) -> Option<StateId> {
        let action = self.action?;
        let number = if action == ActionFunction::RandomJump {
            self.misc[0]
        } else if action.names_a_state() {
            self.arguments.get(0)?
        } else {
            return None;
        };
        Some(StateId(number.cast_unsigned()))
    }

    /// The frame's letter in sprite lumps, from `A`; `None` past the last
    /// one a lump name can hold.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, StateId};
    ///
    /// let blood = GameDefinitions::builtin().state(StateId(90));
    /// assert_eq!(blood.and_then(|it| it.frame_letter()), Some('C'));
    /// ```
    #[must_use]
    pub fn frame_letter(&self) -> Option<char> {
        b'A'.checked_add(self.frame).map(char::from)
    }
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
/// assert_eq!(game.sprite(state.sprite), Some("TROO"));
/// assert_eq!((state.frame, state.tics), (0, 10));
/// assert_eq!(state.action, Some(ActionFunction::Look));
///
/// // The demon and the spectre go through the same states.
/// let demon = game.first_states(ActorClass::Demon);
/// assert_eq!(demon, game.first_states(ActorClass::Spectre));
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameDefinitions {
    /// The newest standard whose content this holds; `None` for
    /// [`CompatibilityStandard::DEFAULT`].
    limit: Option<CompatibilityStandard>,
    states: Slots<State>,
    sprites: Slots<LumpName>,
    /// The lump of each sound; the first is none.
    sounds: Slots<LumpName>,
    /// The song lumps by number; 0 is none.
    music: Slots<LumpName>,
    /// By thing number; the first is 1.
    things: Slots<ActorDefinition>,
    /// The few classes without a [thing number](ActorClass::thing_number).
    others: Vec<ActorDefinition>,
    /// The thing number that map things of each editor number have.
    map_things: HashMap<u16, u32>,
    /// By kind, in the order of [`AmmoType::ALL`].
    ammunition: Vec<AmmoDefinition>,
    /// By weapon, in the order of [`WeaponType::ALL`].
    weapons: Vec<WeaponDefinition>,
    /// The numbers of the ammunition and the weapons that patches add, by
    /// place.
    added_ammo: Vec<u32>,
    added_weapons: Vec<u32>,
    misc: MiscDefinition,
    /// The strings that differ from the original's, by source name.
    strings: HashMap<String, String>,
    /// The par times that differ from the original's, by map name.
    par_seconds: HashMap<String, u16>,
    /// What WADs say about maps, by map name.
    map_entries: HashMap<LumpName, MapEntry>,
    /// Flats that show a sky, besides `F_SKY1`.
    sky_flats: HashSet<LumpName>,
    episodes: EpisodeList,
    /// The codes of [`Cheat::ALL`].
    cheats: Vec<String>,
}

/// The flat that shows the sky of the map.
const SKY_FLAT: &str = "F_SKY1";

static BUILTIN: LazyLock<GameDefinitions> = LazyLock::new(read::builtin);
static WITH_ID24: LazyLock<GameDefinitions> = LazyLock::new(read::with_id24);

impl GameDefinitions {
    /// The original game's definitions, with the states Boom and MBF add.
    /// See the [example](Self).
    #[must_use]
    pub fn builtin() -> &'static Self {
        &BUILTIN
    }

    /// As [`Self::builtin`], with what ID24 adds. A game has it only if one of
    /// its WADs asks for ID24.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// // The ghoul.
    /// let ghoul = GameDefinitions::with_id24().map_thing(0x9000);
    /// assert_eq!(ghoul.map(|thing| thing.health), Some(50));
    /// assert!(GameDefinitions::builtin().map_thing(0x9000).is_none());
    /// ```
    #[must_use]
    pub fn with_id24() -> &'static Self {
        &WITH_ID24
    }

    /// The state with this number, if there is one. See the [example](Self).
    #[must_use]
    pub fn state(&self, id: StateId) -> Option<&State> {
        self.states.get(usize::try_from(id.0).ok()?)
    }

    /// Every state, in the order of their numbers.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// let mut states = GameDefinitions::builtin().states();
    /// assert!(states.any(|state| state.tics == -1));
    /// ```
    pub fn states(&self) -> impl Iterator<Item = &State> {
        self.states.iter().map(|(_, state)| state)
    }

    /// The four-letter name of a sprite, if there is one with this number.
    /// See the [example](Self).
    #[must_use]
    pub fn sprite(&self, id: SpriteId) -> Option<&str> {
        self.sprites.get(usize::try_from(id.0).ok()?).map(LumpName::as_str)
    }

    /// The name this sprite has in the original, whatever a patch calls it.
    /// What an item gives goes by its sprite's number. See the
    /// [example](Self::replace_text).
    #[must_use]
    pub fn original_sprite(id: SpriteId) -> Option<&'static str> {
        Self::builtin().sprite(id)
    }

    /// The lump of a sound; `None` for no sound. See the
    /// [example](ActorDefinition).
    #[must_use]
    pub fn sound_lump(&self, id: SoundId) -> Option<&str> {
        let index = usize::try_from(id.0).ok().filter(|&index| index > 0)?;
        self.sounds.get(index).map(LumpName::as_str)
    }

    /// The effect that plays a sound; `None` for no sound.
    ///
    /// The effect has the original's lump, and [`Self::effect_lump`] finds the
    /// one to play.
    ///
    /// ```
    /// use redlink_definitions::actors::ActorClass;
    /// use redlink_definitions::{GameDefinitions, SoundEffect};
    ///
    /// let game = GameDefinitions::builtin();
    /// let see = game.actor(ActorClass::Demon).sounds.see;
    /// assert_eq!(game.sound(see), Some(SoundEffect::Monster("DSSGTSIT")));
    /// ```
    #[must_use]
    pub fn sound(&'static self, id: SoundId) -> Option<SoundEffect> {
        let original = Self::builtin().sound_lump(id);
        original.or_else(|| self.sound_lump(id)).map(SoundEffect::Monster)
    }

    /// The lump that plays an effect, which a patch may have renamed.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, SoundEffect};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// game.replace_text("pistol", "bow");
    /// assert_eq!(game.effect_lump(SoundEffect::Pistol), "DSBOW");
    /// assert_eq!(game.effect_lump(SoundEffect::Plasma), "DSPLASMA");
    /// ```
    #[must_use]
    pub fn effect_lump(&self, effect: SoundEffect) -> &str {
        let lump = effect.digital_lump();
        let original = &Self::builtin().sounds;
        let index = original.find(|it| it.as_str() == lump);
        let renamed = index.and_then(|index| self.sounds.get(index));
        renamed.map_or(lump, LumpName::as_str)
    }

    /// The lump that plays a song of the original, which a patch may have
    /// renamed. Any other lump stands for itself.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, LumpName};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// game.replace_text("runnin", "walkin");
    /// let first = LumpName::parse("D_RUNNIN")?;
    /// assert_eq!(game.music_lump(first).as_str(), "D_WALKIN");
    /// # Ok::<(), redlink_definitions::LumpNameError>(())
    /// ```
    #[must_use]
    pub fn music_lump(&self, song: LumpName) -> LumpName {
        let original = &Self::builtin().music;
        let index = original.find(|&it| it == song);
        let renamed = index.and_then(|index| self.music.get(index));
        renamed.copied().unwrap_or(song)
    }

    /// The properties of a class. See the [example](ActorDefinition).
    #[must_use]
    pub fn actor(&self, class: ActorClass) -> &ActorDefinition {
        static NONE: LazyLock<ActorDefinition> =
            LazyLock::new(|| ActorDefinition::empty(ActorClass::Thing(0)));
        let found = match class.thing_number() {
            Some(number) => self.thing(number),
            None => self.others.iter().find(|actor| actor.class == class),
        };
        // Only a number no thing has finds nothing.
        found.unwrap_or(&NONE)
    }

    /// The thing with this number, as in DeHackEd's `Thing` blocks; the first
    /// is 1. See the [example](Self::replace_thing).
    #[must_use]
    pub fn thing(&self, number: u32) -> Option<&ActorDefinition> {
        self.things.get(usize::try_from(number).ok()?)
    }

    /// Changes the thing with this number to `thing`, for its map things as
    /// well. Does nothing if there is no such thing.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::ActorClass;
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let mut zombie = *game.thing(2).ok_or("no thing 2")?;
    /// assert_eq!(zombie.class, ActorClass::ZombieMan);
    /// zombie.editor_number = Some(9_001);
    /// game.replace_thing(2, zombie);
    /// assert_eq!(game.map_thing(9_001), Some(&zombie));
    /// assert_eq!(game.map_thing(3_004), None);
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn replace_thing(&mut self, number: u32, thing: ActorDefinition) {
        if self.thing_or_new(number).is_some()
            && let Ok(index) = usize::try_from(number)
        {
            self.things.set(index, thing);
            self.others = read::others(&self.things);
            self.map_things = read::map_things(&self.things);
        }
    }

    /// Changes the state with this number to `state`. Does nothing if there
    /// is no such state.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, State, StateId};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let state = *game.state(StateId(174)).ok_or("no state 174")?;
    /// game.replace_state(StateId(174), State { tics: 3, ..state });
    /// assert_eq!(game.state(StateId(174)).map(|it| it.tics), Some(3));
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn replace_state(&mut self, id: StateId, state: State) {
        if self.state_or_new(id).is_some()
            && let Ok(number) = usize::try_from(id.0)
        {
            self.states.set(number, state);
        }
    }

    /// What map things of `editor_number` are: actors, items, decorations
    /// or the marker of a teleport destination. `None` for player starts and
    /// for unknown numbers.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// let game = GameDefinitions::builtin();
    /// let lamp = game.map_thing(85).ok_or("no lamp")?;
    /// assert!(lamp.flags.solid && !lamp.flags.special);
    /// assert!(game.map_thing(1).is_none());
    /// # Ok::<(), &'static str>(())
    /// ```
    #[must_use]
    pub fn map_thing(&self, editor_number: u16) -> Option<&ActorDefinition> {
        self.thing(*self.map_things.get(&editor_number)?)
    }

    /// The class of the actor that map things of `editor_number` spawn;
    /// `None` for what [is static](Self::is_static).
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::ActorClass;
    ///
    /// let game = GameDefinitions::builtin();
    /// let imp = game.map_actor(3001).map(|actor| actor.class);
    /// assert_eq!(imp, Some(ActorClass::DoomImp));
    /// // A shotgun.
    /// assert!(game.map_actor(2001).is_none());
    /// ```
    #[must_use]
    pub fn map_actor(&self, editor_number: u16) -> Option<&ActorDefinition> {
        self.map_thing(editor_number).filter(|thing| !self.is_static(thing))
    }

    /// The item or decoration that map things of `editor_number` are; `None`
    /// for actors and for what is never drawn.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// let game = GameDefinitions::builtin();
    /// assert!(game.static_thing(2001).is_some_and(|gun| gun.flags.special));
    /// // An imp and a teleport destination.
    /// assert!(game.static_thing(3001).is_none());
    /// assert!(game.static_thing(14).is_none());
    /// ```
    #[must_use]
    pub fn static_thing(&self, editor_number: u16) -> Option<&ActorDefinition> {
        self.map_thing(editor_number)
            .filter(|thing| self.is_static(thing) && !thing.flags.no_sector)
    }

    /// Whether map things of this kind are not [actors](Self::map_actor) but
    /// lie still until something moves them: items, and decorations that
    /// only show the same pictures over and over.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, State, StateId};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let is_static = |game: &GameDefinitions, number| {
    ///     game.map_thing(number).map(|thing| game.is_static(thing))
    /// };
    /// // A stimpack, a tall blue torch and an imp.
    /// let found = [2011, 44, 3001].map(|number| is_static(&game, number));
    /// assert_eq!(found, [true, true, false].map(Some));
    /// // A dead lost soul vanishes after a few tics.
    /// assert_eq!(is_static(&game, 23), Some(false));
    ///
    /// // A patch lets the torch burn down.
    /// let torch = game.map_thing(44).ok_or("no torch")?.states.spawn;
    /// let state = *game.state(torch).ok_or("no state")?;
    /// game.replace_state(torch, State { next: StateId::NULL, ..state });
    /// assert_eq!(is_static(&game, 44), Some(false));
    /// # Ok::<(), &'static str>(())
    /// ```
    #[must_use]
    pub fn is_static(&self, thing: &ActorDefinition) -> bool {
        thing.flags.special
            || (matches!(thing.class, ActorClass::Thing(_))
                && self.lies_still(thing))
    }

    /// Whether things of this kind do no more than show the same pictures
    /// over and over: they are not shootable, and the states they spawn in
    /// have no action functions and come back to the first or last forever.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// let game = GameDefinitions::builtin();
    /// let still = |number| game.map_thing(number).map(|it| game.lies_still(it));
    /// // A stimpack, a dead lost soul and a barrel.
    /// let found = [2011, 23, 2035].map(still);
    /// assert_eq!(found, [true, false, false].map(Some));
    /// ```
    #[must_use]
    pub fn lies_still(&self, thing: &ActorDefinition) -> bool {
        if thing.flags.shootable {
            return false;
        }
        let first = thing.states.spawn;
        let mut id = first;
        // No row of states is longer than all of them.
        for _ in self.states() {
            let Some(state) = self.state(id) else { return true };
            if state.action.is_some() {
                return false;
            }
            if state.tics == -1 || state.next == first {
                return true;
            }
            if state.next == StateId::NULL {
                return false;
            }
            id = state.next;
        }
        false
    }

    /// Where a class starts in the states. See the [example](Self).
    #[must_use]
    pub fn first_states(&self, class: ActorClass) -> FirstStates {
        self.actor(class).states
    }

    /// The weapons this game has: those of ID24 only if it asks for them.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// assert_eq!(GameDefinitions::builtin().weapon_types().count(), 9);
    /// assert_eq!(GameDefinitions::with_id24().weapon_types().count(), 11);
    /// ```
    pub fn weapon_types(&self) -> impl Iterator<Item = WeaponType> {
        let known = WeaponType::ALL.into_iter().take(self.weapons.len());
        known.chain(places(&self.added_weapons).map(WeaponType::Added))
    }

    /// The ammunition and states of a weapon.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::{AmmoType, WeaponType};
    ///
    /// let bfg = GameDefinitions::builtin().weapon(WeaponType::Bfg9000);
    /// assert_eq!((bfg.ammo_type, bfg.ammo_use), (Some(AmmoType::Cells), 40));
    /// ```
    #[must_use]
    pub fn weapon(&self, weapon: WeaponType) -> WeaponDefinition {
        self.weapons.get(weapon.index()).copied().unwrap_or_default()
    }

    /// Changes what a weapon uses and where its states start.
    ///
    /// ```
    /// use redlink_definitions::actors::WeaponType;
    /// use redlink_definitions::{GameDefinitions, WeaponDefinition};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let bfg = game.weapon(WeaponType::Bfg9000);
    /// let cheap = WeaponDefinition { ammo_per_shot: Some(1), ..bfg };
    /// game.replace_weapon(WeaponType::Bfg9000, cheap);
    /// assert_eq!(game.weapon(WeaponType::Bfg9000), cheap);
    /// assert_eq!((bfg.ammo_needed(), cheap.ammo_needed()), (40, 1));
    /// ```
    pub fn replace_weapon(
        &mut self,
        weapon: WeaponType,
        definition: WeaponDefinition,
    ) {
        if let Some(old) = self.weapons.get_mut(weapon.index()) {
            *old = definition;
        }
    }

    /// The numbers that belong to no table. See the
    /// [example](Self::replace_misc).
    #[must_use]
    pub const fn misc(&self) -> MiscDefinition {
        self.misc
    }

    /// Changes the numbers that belong to no table.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, MiscDefinition};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// assert_eq!(game.misc().initial_health, 100);
    /// let weak = MiscDefinition { initial_health: 1, ..game.misc() };
    /// game.replace_misc(weak);
    /// assert_eq!(game.misc(), weak);
    /// ```
    pub const fn replace_misc(&mut self, misc: MiscDefinition) {
        self.misc = misc;
    }

    /// The string with this source name that `mission`'s game shows, such as
    /// `E1TEXT`. See the [example](Self::replace_string).
    #[must_use]
    pub fn string(&self, mission: GameMission, name: &str) -> Option<&str> {
        let replaced = self.strings.get(name).map(String::as_str);
        replaced.or_else(|| mission.string(name))
    }

    /// The string with this source name that every game shares, such as
    /// `GOTARMOR`. See the [example](Self::replace_string).
    #[must_use]
    pub fn common_string(&self, name: &str) -> Option<&str> {
        let replaced = self.strings.get(name).map(String::as_str);
        replaced.or_else(|| common_string(name))
    }

    /// Changes the string with this source name, in every game that has it.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, GameMission};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let original = GameMission::DoomII.string("HUSTR_1");
    /// assert_eq!(game.string(GameMission::DoomII, "HUSTR_1"), original);
    /// game.replace_string("HUSTR_1", "level 1: the cellar");
    /// let title = game.string(GameMission::DoomII, "HUSTR_1");
    /// assert_eq!(title, Some("level 1: the cellar"));
    /// game.replace_string("GOTARMOR", "A coat.");
    /// assert_eq!(game.common_string("GOTARMOR"), Some("A coat."));
    /// ```
    pub fn replace_string(&mut self, name: &str, text: &str) {
        self.strings.insert(name.to_owned(), text.to_owned());
    }

    /// Replaces what reads `old` in the original: every string, whatever its
    /// name, and the names of sprites, sounds and songs, without `DS` and
    /// `D_`. Returns whether there is any. DeHackEd patches name texts this
    /// way.
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, SpriteId, StateId};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// assert!(game.replace_text("Picked up a stimpack.", "Ouch!"));
    /// assert_eq!(game.common_string("GOTSTIM"), Some("Ouch!"));
    /// assert!(!game.replace_text("Ouch!", "Picked up a stimpack."));
    ///
    /// assert!(game.replace_text("TROO", "FROG"));
    /// assert_eq!(game.sprite(SpriteId(0)), Some("FROG"));
    /// let original = GameDefinitions::original_sprite(SpriteId(0));
    /// assert_eq!(original, Some("TROO"));
    /// ```
    pub fn replace_text(&mut self, old: &str, new: &str) -> bool {
        let mut found = false;
        for table in NameTable::ALL {
            let number = table.number_of(old);
            if let (Some(number), Some(new)) = (number, table.lump(new)) {
                found |= self.replace_name(table, number, new);
            }
        }
        for name in names_of(old) {
            self.replace_string(name, new);
            found = true;
        }
        found
    }

    /// The par time of a map in seconds, if it has one. A
    /// [map entry](Self::map_entry) wins over a patch.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// assert_eq!(game.par_seconds("MAP01"), Some(30));
    /// game.replace_par_seconds("MAP01", 70);
    /// assert_eq!(game.par_seconds("map01"), Some(70));
    /// ```
    #[must_use]
    pub fn par_seconds(&self, map: &str) -> Option<u16> {
        let entry = self.map_entry(map).and_then(|entry| entry.par_seconds);
        let patched = || self.par_seconds.get(&map.to_ascii_uppercase());
        entry
            .filter(|&seconds| seconds > 0)
            .or_else(|| patched().copied())
            .or_else(|| par_seconds(map))
    }

    /// Changes the par time of a map. See the
    /// [example](Self::par_seconds).
    pub fn replace_par_seconds(&mut self, map: &str, seconds: u16) {
        self.par_seconds.insert(map.to_ascii_uppercase(), seconds);
    }

    /// What a WAD says about a map, if any does. See the
    /// [example](MapEntry).
    #[must_use]
    pub fn map_entry(&self, map: &str) -> Option<&MapEntry> {
        self.map_entries.get(&LumpName::parse(map).ok()?)
    }

    /// All maps that WADs say something about. See the
    /// [example](MapEntry).
    pub fn map_entries(&self) -> impl Iterator<Item = (LumpName, &MapEntry)> {
        self.map_entries.iter().map(|(&map, entry)| (map, entry))
    }

    /// Changes all that a WAD says about a map. See the
    /// [example](MapEntry).
    pub fn replace_map_entry(&mut self, map: LumpName, entry: MapEntry) {
        self.map_entries.insert(map, entry);
    }

    /// Whether a floor or ceiling with this flat shows a sky, where shots
    /// vanish: `F_SKY1`, and the flats [added](Self::add_sky_flat).
    ///
    /// ```
    /// use redlink_definitions::{GameDefinitions, LumpName};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let clouds = LumpName::parse("F_CLOUDS")?;
    /// assert!(game.is_sky_flat(LumpName::parse("F_SKY1")?));
    /// assert!(!game.is_sky_flat(clouds));
    /// game.add_sky_flat(clouds);
    /// assert!(game.is_sky_flat(clouds));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn is_sky_flat(&self, flat: LumpName) -> bool {
        flat.as_str() == SKY_FLAT || self.sky_flats.contains(&flat)
    }

    /// Makes a flat show a sky, as a WAD can. See the
    /// [example](Self::is_sky_flat).
    pub fn add_sky_flat(&mut self, flat: LumpName) {
        self.sky_flats.insert(flat);
    }

    /// What WADs make of the episodes in the New Game menu. See the
    /// [example](EpisodeList).
    #[must_use]
    pub const fn episodes(&self) -> &EpisodeList {
        &self.episodes
    }

    /// Changes the episodes in the New Game menu. See the
    /// [example](EpisodeList).
    pub const fn episodes_mut(&mut self) -> &mut EpisodeList {
        &mut self.episodes
    }

    /// The kinds of ammunition this game has, with fuel only for ID24.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::AmmoType;
    ///
    /// let has_fuel = |game: &GameDefinitions| {
    ///     game.ammo_types().any(|kind| kind == AmmoType::Fuel)
    /// };
    /// assert!(!has_fuel(GameDefinitions::builtin()));
    /// assert!(has_fuel(GameDefinitions::with_id24()));
    /// ```
    pub fn ammo_types(&self) -> impl Iterator<Item = AmmoType> {
        let known = AmmoType::ALL.into_iter().take(self.ammunition.len());
        known.chain(places(&self.added_ammo).map(AmmoType::Added))
    }

    /// How much there is of a kind of ammunition. See the
    /// [example](Self::replace_ammo).
    #[must_use]
    pub fn ammo(&self, kind: AmmoType) -> AmmoDefinition {
        self.ammunition.get(kind.index()).copied().unwrap_or_default()
    }

    /// Changes how much there is of a kind of ammunition.
    ///
    /// ```
    /// use redlink_definitions::actors::AmmoType;
    /// use redlink_definitions::{AmmoDefinition, GameDefinitions};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let cells = game.ammo(AmmoType::Cells);
    /// assert_eq!((cells.max, cells.per_clip), (300, 20));
    /// let fewer = AmmoDefinition { max: 200, ..cells };
    /// game.replace_ammo(AmmoType::Cells, fewer);
    /// assert_eq!(game.ammo(AmmoType::Cells), fewer);
    /// ```
    pub fn replace_ammo(&mut self, kind: AmmoType, definition: AmmoDefinition) {
        if let Some(old) = self.ammunition.get_mut(kind.index()) {
            *old = definition;
        }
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
        self.weapon(weapon).states
    }

    /// The picture of a weapon that the player holds ready.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::WeaponType;
    ///
    /// let held = GameDefinitions::builtin().held_picture(WeaponType::Fist);
    /// assert_eq!(held.map(|it| it.to_string()).as_deref(), Some("PUNGA0"));
    /// ```
    #[must_use]
    pub fn held_picture(&self, weapon: WeaponType) -> Option<LumpName> {
        let state = self.state(self.weapon_states(weapon).ready)?;
        let (sprite, frame) =
            (self.sprite(state.sprite)?, state.frame_letter()?);
        LumpName::parse(&format!("{sprite}{frame}0")).ok()
    }

    /// The first state under `label`; `None` where the class has no such
    /// behavior. Every class has a `Spawn` state, which may be
    /// [`StateId::NULL`]: such an actor exists, but shows and does nothing.
    ///
    /// ```
    /// use redlink_definitions::actors::{ActorClass, StateLabel};
    /// use redlink_definitions::{GameDefinitions, StateId};
    ///
    /// let game = GameDefinitions::builtin();
    /// let see = game.first_state(ActorClass::Demon, StateLabel::See);
    /// assert_eq!(see, Some(StateId(477)));
    /// let missile = game.first_state(ActorClass::Demon, StateLabel::Missile);
    /// assert_eq!(missile, None);
    ///
    /// // And back from a state to its label.
    /// let label = game.label(ActorClass::Demon, StateId(478));
    /// assert_eq!(label, Some(StateLabel::See));
    /// ```
    #[must_use]
    pub fn first_state(
        &self,
        class: ActorClass,
        label: StateLabel,
    ) -> Option<StateId> {
        let actor = self.first_states(class);
        let weapon = || {
            self.weapon_types()
                .find(|weapon| weapon.class() == class)
                .map(|weapon| self.weapon_states(weapon))
                .unwrap_or_default()
        };
        let id = match label {
            StateLabel::Spawn => return Some(actor.spawn),
            StateLabel::See => actor.see,
            StateLabel::Melee => actor.melee,
            StateLabel::Missile => actor.missile,
            StateLabel::Pain => actor.pain,
            StateLabel::Death => actor.death,
            StateLabel::XDeath => actor.xdeath,
            StateLabel::Raise => actor.raise,
            StateLabel::Heal => StateId::VILE_HEAL,
            StateLabel::Crush if actor.death == StateId::NULL => return None,
            StateLabel::Crush => StateId::GIBS,
            StateLabel::Select => weapon().select,
            StateLabel::Deselect => weapon().deselect,
            StateLabel::Ready => weapon().ready,
            StateLabel::Fire => weapon().fire,
            StateLabel::Flash => weapon().flash,
        };
        (id != StateId::NULL).then_some(id)
    }

    /// The state besides the next that the action function in state `id` may go
    /// to, as [`ActionFunction::RandomJump`] does.
    ///
    /// ```
    /// use redlink_definitions::actors::ActionFunction;
    /// use redlink_definitions::{GameDefinitions, State, StateId};
    ///
    /// let mut game = GameDefinitions::builtin().clone();
    /// let id = StateId(90);
    /// assert_eq!(game.jump_from(id), None);
    /// let state = *game.state(id).ok_or("no blood")?;
    /// let action = Some(ActionFunction::RandomJump);
    /// game.replace_state(id, State { action, misc: [174, 128], ..state });
    /// assert_eq!(game.jump_from(id), Some(StateId(174)));
    /// # Ok::<(), &str>(())
    /// ```
    #[must_use]
    pub fn jump_from(&self, id: StateId) -> Option<StateId> {
        let target = self.state(id)?.jump()?;
        self.state(target).map(|_| target)
    }

    /// The states that follow from `first`, or that a jump reaches,
    /// each once, in the order they follow. [`StateId::NULL`] ends a row of
    /// states and is no part of it.
    ///
    /// ```
    /// use redlink_definitions::actors::ActorClass;
    /// use redlink_definitions::{GameDefinitions, StateId};
    ///
    /// let game = GameDefinitions::builtin();
    /// let blood = game.first_states(ActorClass::Blood).spawn;
    /// let states = game.following_states([blood]);
    /// assert_eq!(states, [90, 91, 92].map(StateId));
    /// ```
    #[must_use]
    pub fn following_states(
        &self,
        first: impl IntoIterator<Item = StateId>,
    ) -> Vec<StateId> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        for first in first {
            let mut ahead = vec![first];
            while let Some(mut id) = ahead.pop() {
                while id != StateId::NULL
                    && let Some(state) = self.state(id)
                    && seen.insert(id)
                {
                    found.push(id);
                    ahead.extend(self.jump_from(id));
                    id = state.next;
                }
            }
        }
        found
    }

    /// Every state an actor or weapon of `class` can be in, label by label.
    ///
    /// ```
    /// use redlink_definitions::actors::ActorClass;
    /// use redlink_definitions::{GameDefinitions, StateId};
    ///
    /// let game = GameDefinitions::builtin();
    /// let states = game.class_states(ActorClass::ZombieMan);
    /// assert_eq!(states.first(), Some(&StateId(174)));
    /// assert_eq!(states.last(), Some(&StateId::GIBS));
    /// ```
    #[must_use]
    pub fn class_states(&self, class: ActorClass) -> Vec<StateId> {
        let mut states = self.following_states(
            StateLabel::ALL
                .into_iter()
                .filter(|&label| label != StateLabel::Heal)
                .filter_map(|label| self.first_state(class, label)),
        );
        let heals = |id: &StateId| {
            self.state(*id).and_then(|state| state.action)
                == Some(ActionFunction::VileChase)
        };
        if states.iter().any(heals) {
            states.extend(self.following_states([StateId::VILE_HEAL]));
        }
        states
    }

    /// Classes the action functions of `class` spawn, each followed by every
    /// class it spawns in turn, without repeats.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::ActorClass;
    ///
    /// let game = GameDefinitions::builtin();
    /// let spawned = game.spawned_classes(ActorClass::DoomImp);
    /// assert_eq!(spawned, [ActorClass::DoomImpBall]);
    /// ```
    #[must_use]
    pub fn spawned_classes(&self, class: ActorClass) -> Vec<ActorClass> {
        let mut found = Vec::new();
        self.collect_spawned_classes(class, &mut found);
        found
    }

    fn collect_spawned_classes(
        &self,
        class: ActorClass,
        found: &mut Vec<ActorClass>,
    ) {
        for id in self.class_states(class) {
            let Some(state) = self.state(id) else { continue };
            let action = state.action;
            let number = match action {
                Some(ActionFunction::Spawn) => Some(state.misc[0]),
                Some(action) if action.names_a_thing() => {
                    state.arguments.get(0)
                }
                _ => None,
            };
            let thing = number
                .and_then(|number| self.thing(number.cast_unsigned()))
                .map(|thing| thing.class);
            for spawned in action
                .into_iter()
                .flat_map(ActionFunction::spawned_classes)
                .chain(thing)
            {
                if !found.contains(&spawned) {
                    found.push(spawned);
                    self.collect_spawned_classes(spawned, found);
                }
            }
        }
    }

    /// The label a state of `class` belongs to: the first one, in the order
    /// of [`StateLabel`], that leads to it before another label's first
    /// state. States have no labels of their own, so this is for reports and
    /// tests. See the [example](Self::first_state).
    #[must_use]
    pub fn label(&self, class: ActorClass, id: StateId) -> Option<StateLabel> {
        let first = StateLabel::ALL
            .map(|label| (label, self.first_state(class, label)));
        if let Some((label, _)) = first.iter().find(|it| it.1 == Some(id)) {
            return Some(*label);
        }
        first.into_iter().find_map(|(label, start)| {
            let mut seen = vec![start?];
            loop {
                let next = self.state(*seen.last()?)?.next;
                if next == id {
                    return Some(label);
                }
                let stops = first.iter().any(|it| it.1 == Some(next));
                if stops || seen.contains(&next) {
                    return None;
                }
                seen.push(next);
            }
        })
    }
}
