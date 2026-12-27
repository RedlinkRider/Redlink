//! State sequences, as DECORATE writes them.

use serde::{Deserialize, Serialize};

use super::{ActionFunction, doom};

/// State sequences by state label. Absent labels mean the actor has no such
/// behavior, such as a monster without a melee attack or that never gibs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorStates {
    /// Initial sequence.
    pub spawn: StateSequence,
    /// Pursuit sequence.
    pub see: Option<StateSequence>,
    /// Close-range attack.
    pub melee: Option<StateSequence>,
    /// Ranged attack.
    pub missile: Option<StateSequence>,
    /// Reaction to damage.
    pub pain: Option<StateSequence>,
    /// Normal death.
    pub death: Option<StateSequence>,
    /// Death from extreme damage.
    pub xdeath: Option<StateSequence>,
    /// Rising from a corpse the arch-vile can raise. Source: `raisestate`.
    pub raise: Option<StateSequence>,
    /// The arch-vile's healing after it raises a corpse. Source:
    /// `S_VILE_HEAL1`.
    pub heal: Option<StateSequence>,
}

impl ActorStates {
    /// The `Crush` sequence, for actors that can die.
    /// See the [example](crate::actors).
    #[must_use]
    pub fn crush(&self) -> Option<&'static StateSequence> {
        self.death.is_some().then_some(&doom::GIBS)
    }

    /// Every defined sequence, starting with `Spawn`.
    /// See the [example](crate::actors).
    pub fn sequences(&self) -> impl Iterator<Item = &StateSequence> {
        [
            Some(&self.spawn),
            self.see.as_ref(),
            self.melee.as_ref(),
            self.missile.as_ref(),
            self.pain.as_ref(),
            self.death.as_ref(),
            self.xdeath.as_ref(),
            self.raise.as_ref(),
            self.heal.as_ref(),
            self.crush(),
        ]
        .into_iter()
        .flatten()
    }
}

/// State labels a sequence can jump to.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StateLabel {
    /// Initial state.
    Spawn,
    /// Pursue a target.
    See,
    /// Attack at close range.
    Melee,
    /// Attack at a distance.
    Missile,
    /// React to damage.
    Pain,
    /// Die normally.
    Death,
    /// Die from extreme damage.
    XDeath,
    /// Return from death.
    Raise,
    /// Resurrect a corpse.
    Heal,
    /// Raise the weapon.
    Select,
    /// Lower the weapon.
    Deselect,
    /// Wait for player input.
    Ready,
    /// Fire the weapon.
    Fire,
    /// Show a muzzle flash.
    Flash,
    /// The gibs a corpse becomes when a moving sector crushes it, shared by
    /// every actor with a `Death` sequence. Source: `S_GIBS`.
    Crush,
}

impl StateLabel {
    /// Every label, those of actors before those of weapons.
    pub const ALL: [Self; 15] = [
        Self::Spawn,
        Self::See,
        Self::Melee,
        Self::Missile,
        Self::Pain,
        Self::Death,
        Self::XDeath,
        Self::Raise,
        Self::Heal,
        Self::Select,
        Self::Deselect,
        Self::Ready,
        Self::Fire,
        Self::Flash,
        Self::Crush,
    ];
}

/// The states under one label and the flow control after the last one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StateSequence {
    /// State lines in playback order.
    pub states: &'static [States],
    /// Transition after the last line.
    pub flow: FlowControl,
}

/// One state per frame letter, sharing sprite, duration, brightness and
/// action function, as in a DECORATE state line such as `POSS AB 10 A_Look`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct States {
    /// Four-character sprite name.
    pub sprite: &'static str,
    /// Frame letters, one state each, in order.
    pub frames: &'static str,
    /// Duration of each state in tics; `-1` lasts forever.
    pub tics: i16,
    /// Full brightness, ignoring sector light.
    pub bright: bool,
    /// Lasts half as long with fast monsters, as on Nightmare. DECORATE:
    /// `Fast`.
    pub fast: bool,
    /// Runs on entering each state.
    pub action: Option<ActionFunction>,
    /// What follows the last frame instead of the next line, as a DECORATE
    /// `Goto` or `Stop` within a sequence.
    pub flow: Option<FlowControl>,
}

/// What follows the last state of a sequence, named as in DECORATE.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlowControl {
    /// Restart the same sequence.
    Loop,
    /// Continue at `offset` states into the sequence under `label`.
    Goto {
        /// Destination sequence.
        label: StateLabel,
        /// Number of individual frames to skip in the sequence.
        offset: u8,
    },
    /// Remove the actor, unless its last state lasts forever.
    Stop,
}
