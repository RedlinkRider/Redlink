//! Doom II's cast call after MAP30's text. Source: `F_StartCast`,
//! `F_CastTicker`, `F_CastResponder`.

use crate::ActorState;
use redlink_definitions::actors::{ActorClass, StateLabel};
use redlink_definitions::{
    CAST_CALL, GameDefinitions, GameMission, cast_sound,
};

/// State changes a member walks before it attacks, and before it stops
/// attacking. Source: `castframes`.
const ATTACK_FRAMES: u32 = 12;
const STOP_FRAMES: u32 = 24;
/// How long a state that lasts forever is shown.
const FOREVER_TICS: i32 = 15;

/// Current Doom II cast member, animation state and attack cycle.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_definitions::{GameMission, MapNamingScheme};
/// use redlink_engine::{CAST_MAP, ExitKind, FinalePage, Intermission};
/// use redlink_engine::{IntermissionInput, IntermissionPage, MapExitRoute};
///
/// let level = room::level()?;
/// let map = CAST_MAP.parse()?;
/// let naming_scheme = MapNamingScheme::Numbered;
/// let mut screen = Intermission::new(&IntermissionInput {
///     map,
///     naming_scheme,
///     mission: GameMission::DoomII,
///     route: MapExitRoute::new(naming_scheme, map, ExitKind::Normal, |_| false),
///     level: &level,
///     level_tics: 35,
///     did_secret: false,
/// });
/// // Press through the results and the story until the cast walks on.
/// let cast = loop {
///     screen.advance(0.1, true);
///     if let IntermissionPage::Finale(FinalePage::Cast(cast)) = screen.page() {
///         break cast;
///     }
/// };
/// assert_eq!(cast.name(), "ZOMBIEMAN");
/// assert!(cast.sprite_frame().is_some_and(|(sprite, _)| sprite == "POSS"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct CastCall {
    member: usize,
    state: ActorState,
    /// Tics left in the state shown. Source: `casttics`.
    tics: i32,
    /// State changes since walking on or the last attack.
    frames: u32,
    /// Whether the next attack tries melee first; kept across members.
    on_melee: bool,
    attacking: bool,
    dying: bool,
    /// The game whose cast names are shown.
    mission: GameMission,
}

impl CastCall {
    pub(crate) fn new(mission: GameMission) -> Option<Self> {
        let state = ActorState::enter(
            GameDefinitions::builtin(),
            CAST_CALL.first()?.class,
            StateLabel::See,
        )?;
        Some(Self {
            member: 0,
            state,
            tics: state.tics(),
            frames: 0,
            on_melee: false,
            attacking: false,
            dying: false,
            mission,
        })
    }

    /// The shown member's name. See the [example](Self).
    pub fn name(&self) -> &'static str {
        CAST_CALL
            .get(self.member)
            .and_then(|member| self.mission.string(member.name))
            .unwrap_or_default()
    }

    /// Sprite family and frame letter currently shown, if defined.
    /// See the [example](Self).
    pub fn sprite_frame(&self) -> Option<(&'static str, char)> {
        self.state.sprite_frame()
    }

    /// Runs one tic and returns whether the picture or name changed.
    pub(crate) fn tic(
        &mut self,
    ) -> (bool, Option<redlink_definitions::SoundEffect>) {
        let before = (self.member, self.state);
        let member = self.member;
        self.tics -= 1;
        if self.tics <= 0 {
            self.change_state();
        }
        let game = GameDefinitions::builtin();
        let sound = if self.member != member {
            CAST_CALL.get(self.member).and_then(|member| {
                game.sound(game.actor(member.class).sounds.see)
            })
        } else if before.1 != self.state {
            cast_sound(self.state.id())
        } else {
            None
        };
        (before != (self.member, self.state), sound)
    }

    /// Kills the shown member, unless it is already dying.
    pub(crate) fn kill(&mut self) -> Option<redlink_definitions::SoundEffect> {
        if self.dying {
            return None;
        }
        let death = self.state.enter_label(StateLabel::Death)?;
        self.dying = true;
        self.state = death;
        self.tics = death.tics();
        self.frames = 0;
        self.attacking = false;
        let game = GameDefinitions::builtin();
        game.sound(game.actor(self.state.class()).sounds.death)
    }

    fn change_state(&mut self) {
        let following =
            (self.state.tics() != -1).then(|| self.state.following()).flatten();
        // The player's attack ends after its first state.
        let player_attack = self.state.class() == ActorClass::DoomPlayer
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
        if !stop && self.frames == ATTACK_FRAMES {
            self.start_attack();
        }
        let walking = self.state.is_entry(StateLabel::See);
        if stop || (self.attacking && (self.frames == STOP_FRAMES || walking)) {
            self.attacking = false;
            self.frames = 0;
            if let Some(see) = self.state.enter_label(StateLabel::See) {
                self.state = see;
            }
        }
        self.tics = match self.state.tics() {
            -1 => FOREVER_TICS,
            tics => tics,
        };
    }

    /// Shows an attack, melee and missile in turn, or whichever the actor
    /// has.
    fn start_attack(&mut self) {
        self.attacking = true;
        let [first, other] = if self.on_melee {
            [StateLabel::Melee, StateLabel::Missile]
        } else {
            [StateLabel::Missile, StateLabel::Melee]
        };
        self.on_melee = !self.on_melee;
        if let Some(attack) = self
            .state
            .enter_label(first)
            .or_else(|| self.state.enter_label(other))
        {
            self.state = attack;
        }
    }

    fn walk_on_next(&mut self) {
        let member = (self.member + 1) % CAST_CALL.len();
        let Some(state) = CAST_CALL.get(member).and_then(|member| {
            ActorState::enter(self.state.game(), member.class, StateLabel::See)
        }) else {
            return;
        };
        self.member = member;
        self.state = state;
        self.frames = 0;
        self.dying = false;
    }
}

#[cfg(test)]
mod tests;
