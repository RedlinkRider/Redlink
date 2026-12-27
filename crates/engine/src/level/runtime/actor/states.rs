//! Actor state sequences advanced once per tic.

use redlink_definitions::actors::{
    ActionFunction, ActorClass, ActorDefinition, FlowControl, StateLabel,
    StateSequence, States,
};
use serde::{Deserialize, Serialize};

/// The state an actor is in and the tics left in it.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_definitions::actors::{ActionFunction, ActorClass, StateLabel};
///
/// let level = room::level()?;
/// let imp = level.actors().next().ok_or("no imp")?;
/// let state = imp.state().ok_or("no state")?;
/// assert_eq!(state.class(), ActorClass::DoomImp);
/// assert_eq!(state.definition().class, state.class());
/// assert_eq!((state.label(), state.index()), (Some(StateLabel::Spawn), 0));
/// assert_eq!(state.sprite_frame(), Some(("TROO", 'A')));
/// assert_eq!(state.action(), Some(ActionFunction::Look));
/// assert!(!state.is_bright());
/// println!("{} tics left", state.tics());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(into = "SavedState", try_from = "SavedState")]
pub struct ActorState {
    definition: &'static ActorDefinition,
    label: StateLabel,
    /// State within the label's sequence, one per frame letter.
    index: u8,
    /// Tics left; `-1` lasts forever.
    tics: i16,
    /// Whether fast states last half as long, as with fast monsters.
    fast: bool,
}

/// An actor's state in a saved game, which names the class.
#[derive(Deserialize, Serialize)]
struct SavedState {
    class: ActorClass,
    label: StateLabel,
    index: u8,
    tics: i16,
    fast: bool,
}

impl From<ActorState> for SavedState {
    fn from(state: ActorState) -> Self {
        let ActorState { definition, label, index, tics, fast } = state;
        Self { class: definition.class, label, index, tics, fast }
    }
}

impl TryFrom<SavedState> for ActorState {
    type Error = String;

    fn try_from(saved: SavedState) -> Result<Self, Self::Error> {
        let SavedState { class, label, index, tics, fast } = saved;
        Self::enter_at(class, label, index)
            .map(|state| Self { tics, fast, ..state })
            .ok_or_else(|| format!("{class:?} has no state {label:?} {index}"))
    }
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
    pub(crate) fn enter(class: ActorClass, label: StateLabel) -> Option<Self> {
        Self::enter_at(class, label, 0)
    }

    /// The state of `class` that is `index` states into `label`'s sequence,
    /// freshly entered.
    #[must_use]
    pub(crate) fn enter_at(
        class: ActorClass,
        label: StateLabel,
        index: u8,
    ) -> Option<Self> {
        let definition = class.definition();
        let (state, _) = state_at(sequence(definition, label)?, index)?;
        Some(Self { definition, label, index, tics: state.tics, fast: false })
    }

    /// Makes fast states last half as long from this one on, as classic
    /// Doom does for monsters on Nightmare. Call on a newly entered state.
    pub(crate) fn with_fast_monsters(mut self, fast: bool) -> Self {
        self.fast = fast;
        let fast_state = sequence(self.definition, self.label)
            .and_then(|sequence| state_at(sequence, self.index))
            .is_some_and(|(state, _)| state.fast);
        if fast && fast_state && self.tics > 1 {
            self.tics /= 2;
        }
        self
    }

    /// The first state under `label` of the same actor class.
    pub(crate) fn enter_label(&self, label: StateLabel) -> Option<Self> {
        Self::enter(self.class(), label)
            .map(|state| state.with_fast_monsters(self.fast))
    }

    /// Whether the class has a state under `label`.
    pub(crate) fn has(&self, label: StateLabel) -> bool {
        sequence(self.definition, label).is_some()
    }

    /// Whether this is the first state under `label`.
    #[must_use]
    pub(crate) fn is_entry(&self, label: StateLabel) -> bool {
        self.label == label && self.index == 0
    }

    /// The class of the actor in this state. See the [example](Self).
    #[must_use]
    pub const fn class(&self) -> ActorClass {
        self.definition.class
    }

    #[must_use]
    /// Actor definition whose state sequences this state follows.
    /// See the [example](Self).
    pub const fn definition(&self) -> &'static ActorDefinition {
        self.definition
    }

    #[must_use]
    /// State label whose sequence contains the current state.
    /// See the [example](Self).
    pub const fn label(&self) -> Option<StateLabel> {
        Some(self.label)
    }

    /// Position of this state within its label's sequence.
    /// See the [example](Self).
    #[must_use]
    pub const fn index(&self) -> u8 {
        self.index
    }

    /// Tics left in this state; `-1` lasts forever. See the [example](Self).
    #[must_use]
    pub const fn tics(&self) -> i16 {
        self.tics
    }

    /// Sprite name and frame letter of this state. See the [example](Self).
    #[must_use]
    pub fn sprite_frame(&self) -> Option<(&'static str, char)> {
        let sequence = sequence(self.definition, self.label)?;
        state_at(sequence, self.index)
            .map(|(state, frame)| (state.sprite, frame))
    }

    /// Whether this state is drawn at full brightness, ignoring sector light.
    /// See the [example](Self).
    #[must_use]
    pub fn is_bright(&self) -> bool {
        sequence(self.definition, self.label)
            .and_then(|sequence| state_at(sequence, self.index))
            .is_some_and(|(state, _)| state.bright)
    }

    /// Action function this state runs on entry. See the [example](Self).
    #[must_use]
    pub fn action(&self) -> Option<ActionFunction> {
        let sequence = sequence(self.definition, self.label)?;
        state_at(sequence, self.index).and_then(|(state, _)| state.action)
    }

    /// Shortens the first state of a map-spawned actor, as classic Doom
    /// does so actors of one kind do not animate in step.
    pub(crate) fn randomize_tics(&mut self, random_byte: u8) {
        if self.tics > 0 {
            self.tics = 1 + i16::from(random_byte) % self.tics;
        }
    }

    /// Shortens the state by `tics`, leaving at least one, as classic
    /// missiles do when they spawn or explode.
    pub(crate) fn shorten_tics(&mut self, tics: u8) {
        if self.tics > 0 {
            self.tics = (self.tics - i16::from(tics)).max(1);
        }
    }

    pub(crate) fn tic(&mut self) -> StateTic {
        if self.tics == -1 {
            return StateTic::Continue;
        }
        self.tics = self.tics.saturating_sub(1);
        if self.tics > 0 {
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

    /// The state after this one; `None` when the sequence stops.
    #[must_use]
    pub(crate) fn following(&self) -> Option<Self> {
        self.next().and_then(|(label, index)| {
            Self::enter_at(self.class(), label, index)
                .map(|next| next.with_fast_monsters(self.fast))
        })
    }

    fn next(&self) -> Option<(StateLabel, u8)> {
        let sequence = sequence(self.definition, self.label)?;
        let (states, _) = state_at(sequence, self.index)?;
        let index = self.index.checked_add(1)?;
        let next = state_at(sequence, index);
        let line_ends =
            next.is_none_or(|(next, _)| !std::ptr::eq(next, states));
        let flow = match states.flow {
            Some(flow) if line_ends => flow,
            _ if next.is_some() => return Some((self.label, index)),
            _ => sequence.flow,
        };
        match flow {
            FlowControl::Loop => Some((self.label, 0)),
            FlowControl::Goto { label, offset } => Some((label, offset)),
            FlowControl::Stop => None,
        }
    }
}

fn sequence(
    definition: &'static ActorDefinition,
    label: StateLabel,
) -> Option<&'static StateSequence> {
    let states = &definition.states;
    match label {
        StateLabel::Spawn => Some(&states.spawn),
        StateLabel::See => states.see.as_ref(),
        StateLabel::Melee => states.melee.as_ref(),
        StateLabel::Missile => states.missile.as_ref(),
        StateLabel::Pain => states.pain.as_ref(),
        StateLabel::Death => states.death.as_ref(),
        StateLabel::XDeath => states.xdeath.as_ref(),
        StateLabel::Raise => states.raise.as_ref(),
        StateLabel::Heal => states.heal.as_ref(),
        StateLabel::Crush => states.crush(),
        StateLabel::Select
        | StateLabel::Deselect
        | StateLabel::Ready
        | StateLabel::Fire
        | StateLabel::Flash => {
            let weapon = &definition.weapon.as_ref()?.states;
            match label {
                StateLabel::Select => Some(&weapon.select),
                StateLabel::Deselect => Some(&weapon.deselect),
                StateLabel::Ready => Some(&weapon.ready),
                StateLabel::Fire => Some(&weapon.fire),
                _ => weapon.flash.as_ref(),
            }
        }
    }
}

fn state_at(
    sequence: &'static StateSequence,
    index: u8,
) -> Option<(&'static States, char)> {
    let mut index = usize::from(index);
    for states in sequence.states {
        let count = states.frames.len();
        if index < count {
            return Some((states, states.frames.chars().nth(index)?));
        }
        index -= count;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{ActorState, StateTic};
    use redlink_definitions::actors::{ActionFunction, ActorClass, StateLabel};

    fn enter(class: ActorClass, label: StateLabel) -> ActorState {
        ActorState::enter(class, label).unwrap()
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
    fn a_stop_within_a_sequence_ends_it_after_that_line() {
        for index in [0, 1] {
            let plasma = ActorClass::PlasmaRifle;
            let mut flash =
                ActorState::enter_at(plasma, StateLabel::Flash, index).unwrap();
            assert_eq!(run(&mut flash, 3), StateTic::Continue);
            assert_eq!(run(&mut flash, 1), StateTic::Remove);
        }
    }
}
