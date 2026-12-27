//! Doom II's cast call after MAP30's text. Source: `F_StartCast`,
//! `F_CastTicker`, `F_CastResponder`.

use crate::ActorState;
use redlink_definitions::actors::{ActorClass, ActorDefinition, StateLabel};
use redlink_definitions::{CAST_CALL, GameMission, SoundEffect};

/// State changes a member walks before it attacks, and before it stops
/// attacking. Source: `castframes`.
const ATTACK_FRAMES: u32 = 12;
const STOP_FRAMES: u32 = 24;
/// How long a state that lasts forever is shown.
const FOREVER_TICS: i16 = 15;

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
    tics: i16,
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
        let state = see_state(CAST_CALL.first()?.class.definition())?;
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
        let sound = if self.member != member {
            CAST_CALL.get(self.member).and_then(|member| {
                member.class.definition().class.sight_sound()
            })
        } else if before.1 != self.state {
            attack_sound(self.state)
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
        let definition = self.state.definition();
        let death = ActorState::enter(definition, StateLabel::Death, 0)?;
        self.dying = true;
        self.state = death;
        self.tics = death.tics();
        self.frames = 0;
        self.attacking = false;
        definition.class.death_sound()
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
            self.start_attack(definition);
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

    /// Shows an attack, melee and missile in turn, or whichever the actor
    /// has.
    fn start_attack(&mut self, definition: &'static ActorDefinition) {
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

// Doom's F_CastTicker sounds mapped to each Redlink attack sequence.
// Helion also plays the player's sound when entering the attack.
fn attack_sound(state: ActorState) -> Option<SoundEffect> {
    use StateLabel::{Melee, Missile};

    let label = state.label()?;
    let lump = match (state.definition().class, label, state.index()) {
        (ActorClass::DoomPlayer, Missile, 0) => {
            return Some(SoundEffect::SuperShotgun);
        }
        (ActorClass::ZombieMan, Missile, 1) => {
            return Some(SoundEffect::Pistol);
        }
        (ActorClass::ShotgunGuy, Missile, 1)
        | (ActorClass::ChaingunGuy, Missile, 1..=3)
        | (ActorClass::SpiderMastermind, Missile, 1 | 2) => {
            return Some(SoundEffect::Shotgun);
        }
        (ActorClass::Archvile, Missile, 1) => "DSVILATK",
        (ActorClass::Revenant, Melee, 1) => "DSSKESWG",
        (ActorClass::Revenant, Melee, 3) => "DSSKEPCH",
        (ActorClass::Revenant, Missile, 1) => "DSSKEATK",
        (ActorClass::Fatso, Missile, 1 | 4 | 7)
        | (
            ActorClass::BaronOfHell
            | ActorClass::HellKnight
            | ActorClass::Cacodemon,
            Melee | Missile,
            1,
        ) => "DSFIRSHT",
        (ActorClass::DoomImp, Melee | Missile, 2) => "DSCLAW",
        (ActorClass::Demon, Melee, 1) => "DSSGTATK",
        (ActorClass::LostSoul, Missile, 1)
        | (ActorClass::PainElemental, Missile, 2) => "DSSKLATK",
        (ActorClass::Arachnotron, Missile, 1) => {
            return Some(SoundEffect::Plasma);
        }
        (ActorClass::Cyberdemon, Missile, 1 | 3 | 5) => {
            return Some(SoundEffect::Rocket);
        }
        _ => return None,
    };
    Some(SoundEffect::Monster(lump))
}

fn see_state(definition: &'static ActorDefinition) -> Option<ActorState> {
    ActorState::enter(definition, StateLabel::See, 0)
}

#[cfg(test)]
mod tests;
