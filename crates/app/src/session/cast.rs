//! Doom II's cast call after MAP30's text. Source: `F_StartCast`,
//! `F_CastTicker`, `F_CastResponder`.

use redlink_definitions::actors::{ActorClass, ActorDefinition, StateLabel};
use redlink_definitions::{CAST_CALL, GameMission};
use redlink_engine::ActorState;

/// State changes a member walks before it attacks, and before it stops
/// attacking. Source: `castframes`.
const ATTACK_FRAMES: u32 = 12;
const STOP_FRAMES: u32 = 24;
/// How long a state that lasts forever is shown.
const FOREVER_TICS: i16 = 15;

pub(super) struct CastCall {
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
    pub(super) fn new(mission: GameMission) -> Option<Self> {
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
    pub(super) fn name(&self) -> &'static str {
        CAST_CALL
            .get(self.member)
            .and_then(|member| self.mission.string(member.name))
            .unwrap_or_default()
    }

    pub(super) fn sprite_frame(&self) -> Option<(&'static str, char)> {
        self.state.sprite_frame()
    }

    /// Runs the tics up to `tics` since the start; whether anything changed.
    pub(super) fn advance_to(&mut self, tics: u32) -> bool {
        let before = (self.member, self.state);
        while self.elapsed_tics < tics {
            self.elapsed_tics += 1;
            self.tic();
        }
        before != (self.member, self.state)
    }

    /// Kills the shown member, unless it is already dying.
    pub(super) fn kill(&mut self) -> bool {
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

    fn tic(&mut self) {
        self.tics -= 1;
        if self.tics > 0 {
            return;
        }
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
mod tests {
    use redlink_definitions::actors::StateLabel;

    use redlink_definitions::GameMission;

    use super::CastCall;

    fn label(cast: &CastCall) -> StateLabel {
        cast.state.label()
    }

    #[test]
    fn a_member_walks_twelve_states_then_attacks_and_walks_again() {
        let mut cast = CastCall::new(GameMission::DoomII)
            .unwrap_or_else(|| unreachable!());
        assert_eq!(cast.name(), "ZOMBIEMAN");
        // The zombieman's walk states last 4 tics each.
        cast.advance_to(12 * 4 - 1);
        assert_eq!(label(&cast), StateLabel::See);
        cast.advance_to(12 * 4);
        assert_eq!(label(&cast), StateLabel::Missile);
        // Its attack lasts 10, 8 and 8 tics before it walks again.
        cast.advance_to(12 * 4 + 26);
        assert_eq!(label(&cast), StateLabel::See);
        assert!(!cast.attacking);
    }

    #[test]
    fn a_killed_member_dies_once_then_the_next_walks_on() {
        let mut cast = CastCall::new(GameMission::DoomII)
            .unwrap_or_else(|| unreachable!());
        assert!(cast.kill());
        assert!(!cast.kill());
        assert_eq!(label(&cast), StateLabel::Death);
        // The zombieman falls in 4 states of 5 tics, then lies for 15.
        cast.advance_to(4 * 5 + 15 - 1);
        assert_eq!(cast.name(), "ZOMBIEMAN");
        cast.advance_to(4 * 5 + 15);
        assert_eq!(cast.name(), "SHOTGUN GUY");
        assert_eq!(label(&cast), StateLabel::See);
        assert!(cast.kill());
    }
}
