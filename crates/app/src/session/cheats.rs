//! What each typed cheat does to the running level.

use std::sync::Arc;

use redlink_definitions::GameMessage;
use redlink_engine::{CheatAction, LevelOptions, SkillLevel};

use super::music::cheat_track;
use super::{CampaignTransition, Progress, Session, SessionState};
use crate::controls::RuntimeController;

impl Session {
    pub(crate) fn cheat_character(&mut self, character: char) {
        if !matches!(self.state, SessionState::Playing) {
            return;
        }
        let game = self.definitions();
        let Some(action) = self.cheat_input.push(character, game) else {
            return;
        };
        let player = self.runtime.as_ref().and_then(RuntimeController::player);
        // QUIRK: Nightmare refuses most cheats, as the released executables
        // do; linuxdoom-1.10 has the check in `ST_Responder` commented out.
        // Switched by `nightmare_refuses_cheats`.
        if action.refused_on_nightmare()
            && player.is_some_and(|(level, _)| {
                level.skill() == SkillLevel::Nightmare
                    && level.profile().flags.nightmare_refuses_cheats
            })
        {
            return;
        }
        let position = player.map(|(_, body)| position_message(body));
        let message = match action {
            CheatAction::GodMode => self.runtime.as_mut().map(|runtime| {
                if runtime.toggle_god_mode() {
                    GameMessage::DegreelessnessOn
                } else {
                    GameMessage::DegreelessnessOff
                }
            }),
            CheatAction::AllWeapons | CheatAction::AllWeaponsAndKeys => {
                let keys = action == CheatAction::AllWeaponsAndKeys;
                self.runtime.as_mut().map(|runtime| {
                    runtime.give_all_weapons(keys);
                    if keys {
                        GameMessage::AllWeaponsAndKeys
                    } else {
                        GameMessage::AllWeapons
                    }
                })
            }
            CheatAction::NoClipping => self.runtime.as_mut().map(|runtime| {
                if runtime.toggle_no_clipping() {
                    GameMessage::NoClippingOn
                } else {
                    GameMessage::NoClippingOff
                }
            }),
            CheatAction::Choppers => self.runtime.as_mut().map(|runtime| {
                runtime.give_choppers();
                GameMessage::Choppers
            }),
            CheatAction::Position => position,
            CheatAction::Behold(None) => Some(GameMessage::BeholdPowers),
            CheatAction::Behold(Some(power)) => {
                self.runtime.as_mut().map(|runtime| {
                    runtime.toggle_power(power);
                    GameMessage::PowerToggled
                })
            }
            CheatAction::Music { first, second } => {
                let track = self.map_naming_scheme.and_then(|scheme| {
                    cheat_track(
                        self.resources.as_deref()?,
                        scheme,
                        first,
                        second,
                    )
                });
                if let Some(track) = track {
                    self.song = Some(track);
                    Some(GameMessage::MusicChanged)
                } else {
                    Some(GameMessage::MusicSelectionImpossible)
                }
            }
            CheatAction::AutomapReveal => {
                if let Some(automap) = &mut self.automap {
                    automap.cycle_cheat();
                }
                None
            }
            CheatAction::LevelWarp { .. } => None,
        };
        if let Some(message) = message {
            self.messages.push(message);
        }
        if !matches!(action, CheatAction::LevelWarp { .. }) {
            return;
        }
        let (Some(resources), Some(naming_scheme), Some(runtime)) =
            (&self.resources, self.map_naming_scheme, &self.runtime)
        else {
            return;
        };
        let Some(map) = crate::map_progression::cheat_destination(
            resources,
            naming_scheme,
            action,
        ) else {
            tracing::debug!(?action, "cheat map is not available");
            return;
        };
        let (skill, _, _) = runtime.campaign_state();
        self.pending_campaign = Some(CampaignTransition {
            resources: Arc::clone(resources),
            map,
            options: LevelOptions { skill, ..self.level_options },
            inventory: None,
            show_loading_message: true,
            progress: Progress::default(),
            saved: None,
        });
    }
}

/// The `IDMYPOS` message: the player's angle as a binary angle and its
/// position in fixed point. Source: `cheat_mypos`.
fn position_message(body: &redlink_engine::PlayerBody) -> GameMessage {
    const TURN: f64 = 4_294_967_296.0;
    const FRACTION: f64 = 65_536.0;
    let turns = body.yaw_radians().rem_euclid(std::f64::consts::TAU)
        / std::f64::consts::TAU;
    let position = body.position();
    GameMessage::Position {
        angle: (turns * TURN) as u64 as u32,
        x: (position.x * FRACTION) as i64 as i32,
        y: (position.y * FRACTION) as i64 as i32,
    }
}
