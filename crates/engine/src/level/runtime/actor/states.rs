//! The numbered state an actor is in, advanced once per tic.

use redlink_definitions::actors::{ActionFunction, ActorClass, StateLabel};
use redlink_definitions::{
    ActorDefinition, GameDefinitions, LumpName, State, StateArguments, StateId,
};
use serde::{Deserialize, Serialize};

use crate::level::RestoreError;
use crate::level::runtime::Definitions;

/// The state an actor is in and the tics left in it.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_definitions::StateId;
/// use redlink_definitions::actors::{ActionFunction, ActorClass, StateLabel};
///
/// let level = room::level()?;
/// let imp = level.actors().next().ok_or("no imp")?;
/// let state = imp.state().ok_or("no state")?;
/// assert_eq!(state.class(), ActorClass::DoomImp);
/// assert_eq!(state.definition().class, state.class());
/// assert_eq!(state.id(), StateId(442));
/// assert_eq!(state.label(), Some(StateLabel::Spawn));
/// assert_eq!(state.sprite_frame(), Some(("TROO", 'A')));
/// assert_eq!(state.action(), Some(ActionFunction::Look));
/// assert!(!state.is_bright());
/// println!("{} tics left", state.tics());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ActorState {
    /// Where the class and the state are looked up. Not saved: a loaded state
    /// [takes the level's](Self::restored).
    #[serde(skip)]
    game: Definitions,
    class: ActorClass,
    state: StateId,
    /// Tics left; `-1` lasts forever.
    tics: i32,
    /// Whether fast states last half as long, as with fast monsters.
    fast: bool,
}

/// What a tic of an actor's state did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StateTic {
    Continue,
    /// The actor entered a new state, whose action function runs next.
    Entered,
    Remove,
}

impl ActorState {
    /// The first state of `class` under `label`, freshly entered.
    #[must_use]
    pub(crate) fn enter(
        game: &'static GameDefinitions,
        class: ActorClass,
        label: StateLabel,
    ) -> Option<Self> {
        Self::at(game, class, game.first_state(class, label)?)
    }

    /// The state numbered `state`, freshly entered by an actor of `class`.
    #[must_use]
    pub(crate) fn at(
        game: &'static GameDefinitions,
        class: ActorClass,
        state: StateId,
    ) -> Option<Self> {
        let tics = game.state(state)?.tics;
        let game = Definitions(game);
        Some(Self { game, class, state, tics, fast: false })
    }

    /// This state from a saved game, looked up in `game` from now on. Fails if
    /// `game` has no state of that number.
    pub(crate) fn restored(
        self,
        game: &'static GameDefinitions,
    ) -> Result<Self, RestoreError> {
        let Self { class, state, .. } = self;
        if game.state(state).is_none() {
            return Err(RestoreError::UnknownState { class, state: state.0 });
        }
        Ok(Self { game: Definitions(game), ..self })
    }

    /// The definitions the state is looked up in.
    pub(crate) const fn game(&self) -> &'static GameDefinitions {
        self.game.0
    }

    /// Makes fast states last half as long from this one on, as classic
    /// Doom does for monsters on Nightmare. Call on a newly entered state.
    pub(crate) fn with_fast_monsters(mut self, fast: bool) -> Self {
        self.fast = fast;
        if fast && self.tics > 1 && self.numbered().is_some_and(|it| it.fast) {
            self.tics /= 2;
        }
        self
    }

    /// The first state under `label` of the same actor class.
    pub(crate) fn enter_label(&self, label: StateLabel) -> Option<Self> {
        Self::enter(self.game(), self.class, label)
            .map(|state| state.with_fast_monsters(self.fast))
    }

    /// Whether the class has a state under `label`.
    pub(crate) fn has(&self, label: StateLabel) -> bool {
        self.game().first_state(self.class, label).is_some()
    }

    /// Whether this is the first state under `label`.
    #[must_use]
    pub(crate) fn is_entry(&self, label: StateLabel) -> bool {
        self.game().first_state(self.class, label) == Some(self.state)
    }

    fn numbered(&self) -> Option<&'static State> {
        self.game().state(self.state)
    }

    /// The class of the actor in this state. See the [example](Self).
    #[must_use]
    pub const fn class(&self) -> ActorClass {
        self.class
    }

    /// Definition of the class of the actor in this state.
    /// See the [example](Self).
    #[must_use]
    pub fn definition(&self) -> &'static ActorDefinition {
        self.game().actor(self.class)
    }

    /// The number of this state. See the [example](Self).
    #[must_use]
    pub const fn id(&self) -> StateId {
        self.state
    }

    /// State label this state belongs to, for reports and tests; see
    /// [`GameDefinitions::label`]. See the [example](Self).
    #[must_use]
    pub fn label(&self) -> Option<StateLabel> {
        self.game().label(self.class, self.state)
    }

    /// Tics left in this state; `-1` lasts forever. See the [example](Self).
    #[must_use]
    pub const fn tics(&self) -> i32 {
        self.tics
    }

    /// Sprite name and frame letter of this state. See the [example](Self).
    #[must_use]
    pub fn sprite_frame(&self) -> Option<(&'static str, char)> {
        let state = self.numbered()?;
        let sprite = self.game().sprite(state.sprite)?;
        Some((sprite, state.frame_letter()?))
    }

    /// The original's name of the sprite this state shows.
    pub(crate) fn original_sprite(&self) -> Option<&'static str> {
        GameDefinitions::original_sprite(self.numbered()?.sprite)
    }

    /// Whether this state is drawn at full brightness, ignoring sector light.
    /// See the [example](Self).
    #[must_use]
    pub fn is_bright(&self) -> bool {
        self.numbered().is_some_and(|state| state.bright)
    }

    /// The lump that says how this state mixes with what is behind it, if it
    /// has one of its own. Source: ID24's `Tranmap`. See the
    /// [example](Self).
    #[must_use]
    pub fn translucency(&self) -> Option<LumpName> {
        self.numbered()?.translucency
    }

    /// Action function this state runs on entry. See the [example](Self).
    #[must_use]
    pub fn action(&self) -> Option<ActionFunction> {
        self.numbered()?.action
    }

    /// The state's [two extra numbers](State::misc).
    pub(crate) fn misc(&self) -> [i32; 2] {
        self.numbered().map_or([0; 2], |state| state.misc)
    }

    /// What the state's action function takes.
    pub(crate) fn arguments(&self) -> StateArguments {
        self.numbered().map(|state| state.arguments).unwrap_or_default()
    }

    /// Shortens the first state of a map-spawned actor, as classic Doom
    /// does so actors of one kind do not animate in step.
    pub(crate) fn randomize_tics(&mut self, random_byte: u8) {
        if self.tics > 0 {
            self.tics = 1 + i32::from(random_byte) % self.tics;
        }
    }

    /// Shortens the state by `tics`, leaving at least one, as classic
    /// missiles do when they spawn or explode.
    pub(crate) fn shorten_tics(&mut self, tics: u8) {
        if self.tics > 0 {
            self.tics = (self.tics - i32::from(tics)).max(1);
        }
    }

    pub(crate) fn tic(&mut self) -> StateTic {
        if self.tics == -1 {
            return StateTic::Continue;
        }
        // QUIRK: only reaching zero ends a state, so one that starts with less
        // never ends. Source: `P_MobjThinker` and `P_MovePsprites`.
        self.tics = self.tics.saturating_sub(1);
        if self.tics != 0 {
            return StateTic::Continue;
        }
        match self.following() {
            Some(next) => {
                *self = next;
                StateTic::Entered
            }
            None => StateTic::Remove,
        }
    }

    /// The state after this one; `None` when the actor is gone.
    #[must_use]
    pub(crate) fn following(&self) -> Option<Self> {
        self.enter_numbered(self.numbered()?.next)
    }

    /// The state numbered `state`, freshly entered by the same actor; `None`
    /// when that removes the actor.
    pub(crate) fn enter_numbered(&self, state: StateId) -> Option<Self> {
        if state == StateId::NULL {
            return None;
        }
        Self::at(self.game(), self.class, state)
            .map(|state| state.with_fast_monsters(self.fast))
    }
}

#[cfg(test)]
mod tests {
    use super::{ActorState, StateTic};
    use redlink_definitions::actors::{ActionFunction, ActorClass, StateLabel};
    use redlink_definitions::{GameDefinitions, StateId};

    fn enter(class: ActorClass, label: StateLabel) -> ActorState {
        ActorState::enter(GameDefinitions::builtin(), class, label).unwrap()
    }

    fn run(state: &mut ActorState, tics: u32) -> StateTic {
        (0..tics).fold(StateTic::Continue, |_, _| state.tic())
    }

    #[test]
    fn spawn_states_advance_by_frame_and_loop() {
        let mut state = enter(ActorClass::ZombieMan, StateLabel::Spawn);
        assert_eq!(state.sprite_frame(), Some(("POSS", 'A')));
        assert_eq!(state.tics(), 10);
        run(&mut state, 9);
        assert_eq!(state.sprite_frame(), Some(("POSS", 'A')));
        run(&mut state, 1);
        assert_eq!(state.sprite_frame(), Some(("POSS", 'B')));
        run(&mut state, 10);
        assert_eq!(state.sprite_frame(), Some(("POSS", 'A')));
    }

    #[test]
    fn fast_monsters_halve_only_the_states_marked_fast() {
        let mut demon =
            enter(ActorClass::Demon, StateLabel::See).with_fast_monsters(true);
        assert_eq!(demon.tics(), 1);
        run(&mut demon, 1);
        assert_eq!(demon.sprite_frame(), Some(("SARG", 'A')));
        assert_eq!(demon.tics(), 1);
        assert_eq!(demon.enter_label(StateLabel::Melee).unwrap().tics(), 4);
        assert_eq!(demon.enter_label(StateLabel::Death).unwrap().tics(), 8);
        assert_eq!(enter(ActorClass::Demon, StateLabel::See).tics(), 2);
        let imp = enter(ActorClass::DoomImp, StateLabel::See);
        assert_eq!(imp.with_fast_monsters(true).tics(), 3);
    }

    #[test]
    fn goto_continues_under_another_label() {
        let mut state = enter(ActorClass::DoomImp, StateLabel::Pain);
        let mut tics = 0;
        while state.label() == Some(StateLabel::Pain) && tics < 100 {
            assert_ne!(state.tic(), StateTic::Remove);
            tics += 1;
        }
        assert_eq!(state.label(), Some(StateLabel::See));
        assert_eq!(state.sprite_frame(), Some(("TROO", 'A')));
    }

    #[test]
    fn last_states_lasting_forever_hold_and_stop_removes() {
        let mut corpse = enter(ActorClass::ZombieMan, StateLabel::Death);
        assert_ne!(run(&mut corpse, 1_000), StateTic::Remove);
        assert_eq!(corpse.tics(), -1);
        assert_eq!(corpse.label(), Some(StateLabel::Death));

        let mut ball = enter(ActorClass::DoomImpBall, StateLabel::Death);
        assert_ne!(run(&mut ball, 17), StateTic::Remove);
        assert_eq!(ball.sprite_frame(), Some(("BAL1", 'E')));
        assert_eq!(ball.tic(), StateTic::Remove);
    }

    #[test]
    fn entering_a_state_reports_its_action_function() {
        let mut state = enter(ActorClass::ZombieMan, StateLabel::Spawn);
        assert_eq!(state.action(), Some(ActionFunction::Look));
        assert_eq!(run(&mut state, 9), StateTic::Continue);
        assert_eq!(state.tic(), StateTic::Entered);
        assert_eq!(state.action(), Some(ActionFunction::Look));
    }

    #[test]
    fn bright_states_are_reported_per_state() {
        assert!(enter(ActorClass::DoomImpBall, StateLabel::Spawn).is_bright());
        let mut attack = enter(ActorClass::ShotgunGuy, StateLabel::Missile);
        assert!(!attack.is_bright());
        run(&mut attack, 10);
        assert_eq!(attack.sprite_frame(), Some(("SPOS", 'F')));
        assert!(attack.is_bright());
    }

    #[test]
    fn randomized_spawn_tics_stay_within_the_first_state() {
        let mut state = enter(ActorClass::ZombieMan, StateLabel::Spawn);
        state.randomize_tics(255);
        assert_eq!(state.tics(), 6);
        let mut state = enter(ActorClass::ZombieMan, StateLabel::Spawn);
        state.randomize_tics(0);
        assert_eq!(state.tics(), 1);
        let mut corpse = enter(ActorClass::ZombieMan, StateLabel::Death);
        run(&mut corpse, 1_000);
        corpse.randomize_tics(7);
        assert_eq!(corpse.tics(), -1);
    }

    #[test]
    fn a_flash_ends_by_turning_its_light_off() {
        // The two flashes a plasma rifle picks from.
        for state in [79, 80].map(StateId) {
            let mut flash = ActorState::at(
                GameDefinitions::builtin(),
                ActorClass::PlasmaRifle,
                state,
            )
            .unwrap();
            assert_eq!(run(&mut flash, 3), StateTic::Continue);
            assert_eq!(flash.tic(), StateTic::Entered);
            assert_eq!(flash.id(), StateId::LIGHT_DONE);
            assert_eq!(flash.action(), Some(ActionFunction::Light0));
            assert_eq!(flash.following(), None);
        }
    }

    #[test]
    fn an_actor_spawned_without_a_state_stays_and_does_nothing() {
        let mut target = enter(ActorClass::BossTarget, StateLabel::Spawn);
        assert_eq!(target.id(), StateId::NULL);
        assert_eq!(run(&mut target, 1_000), StateTic::Continue);
        assert_eq!(target.action(), None);
    }
}
