//! Doom II's cast call after MAP30's text. Source: `F_StartCast`,
//! `F_CastTicker`, `F_CastResponder`.

use crate::ActorState;
use redlink_definitions::actors::{ActorClass, ActorDefinition, StateLabel};
use redlink_definitions::{CAST_CALL, GameMission};

/// State changes a member walks before it attacks, and before it stops
/// attacking. Source: `castframes`.
const ATTACK_FRAMES: u32 = 12;
const STOP_FRAMES: u32 = 24;
/// How long a state that lasts forever is shown.
const FOREVER_TICS: i16 = 15;

pub struct CastCall {
    member: usize,
    state: ActorState,
    /// Tics left in the state shown. Source: `casttics`.
    tics: i16,
    /// State changes since walking on or the last attack.
    frames: u32,
    /// Whether the next attack tries melee first; kept across members.
    on_melee: bool,
    attacking: bool,
    dying: bool,
    /// Tics run since the cast started.
    elapsed_tics: u32,
    /// The game whose cast names are shown.
    mission: GameMission,
}

impl CastCall {
    pub fn new(mission: GameMission) -> Option<Self> {
        let state = see_state(CAST_CALL.first()?.class.definition())?;
        Some(Self {
            member: 0,
            state,
            tics: state.tics(),
            frames: 0,
            on_melee: false,
            attacking: false,
            dying: false,
            elapsed_tics: 0,
            mission,
        })
    }

    /// The shown member's name.
    pub fn name(&self) -> &'static str {
        CAST_CALL
            .get(self.member)
            .and_then(|member| self.mission.string(member.name))
            .unwrap_or_default()
    }

    pub fn sprite_frame(&self) -> Option<(&'static str, char)> {
        self.state.sprite_frame()
    }

    /// Runs the tics up to `tics` since the start; whether anything changed.
    pub fn advance_to(&mut self, tics: u32) -> bool {
        let mut changed = false;
        while self.elapsed_tics < tics {
            self.elapsed_tics += 1;
            changed |= self.tic();
        }
        changed
    }

    /// Kills the shown member, unless it is already dying.
    pub fn kill(&mut self) -> bool {
        if self.dying {
            return false;
        }
        let definition = self.state.definition();
        let Some(death) = ActorState::enter(definition, StateLabel::Death, 0)
        else {
            return false;
        };
        self.dying = true;
        self.state = death;
        self.tics = death.tics();
        self.frames = 0;
        self.attacking = false;
        true
    }

    /// Runs one tic and returns whether the picture or name changed.
    pub(crate) fn tic(&mut self) -> bool {
        let before = (self.member, self.state);
        self.tics -= 1;
        if self.tics <= 0 {
            self.change_state();
        }
        before != (self.member, self.state)
    }

    fn change_state(&mut self) {
        let definition = self.state.definition();
        let following =
            (self.state.tics() != -1).then(|| self.state.following()).flatten();
        // The player's attack ends after its first state.
        let player_attack = definition.class == ActorClass::DoomPlayer
            && self.state.is_entry(StateLabel::Missile);
        let mut stop = false;
        match following {
            None => self.walk_on_next(),
            Some(_) if player_attack => stop = true,
            Some(next) => {
                self.state = next;
                self.frames += 1;
            }
        }
        let definition = self.state.definition();
        if !stop && self.frames == ATTACK_FRAMES {
            self.attacking = true;
            let [first, other] = if self.on_melee {
                [StateLabel::Melee, StateLabel::Missile]
            } else {
                [StateLabel::Missile, StateLabel::Melee]
            };
            self.on_melee = !self.on_melee;
            if let Some(attack) = ActorState::enter(definition, first, 0)
                .or_else(|| ActorState::enter(definition, other, 0))
            {
                self.state = attack;
            }
        }
        let walking = self.state.is_entry(StateLabel::See);
        if stop || (self.attacking && (self.frames == STOP_FRAMES || walking)) {
            self.attacking = false;
            self.frames = 0;
            if let Some(see) = see_state(definition) {
                self.state = see;
            }
        }
        self.tics = match self.state.tics() {
            -1 => FOREVER_TICS,
            tics => tics,
        };
    }

    fn walk_on_next(&mut self) {
        let member = (self.member + 1) % CAST_CALL.len();
        let Some(state) = CAST_CALL
            .get(member)
            .and_then(|member| see_state(member.class.definition()))
        else {
            return;
        };
        self.member = member;
        self.state = state;
        self.frames = 0;
        self.dying = false;
    }
}

fn see_state(definition: &'static ActorDefinition) -> Option<ActorState> {
    ActorState::enter(definition, StateLabel::See, 0)
}

#[cfg(test)]
mod tests;
