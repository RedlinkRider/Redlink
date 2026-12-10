use std::sync::Arc;

use redlink_definitions::MapNamingScheme;
use redlink_engine::{
    DoomThingKind, ExitKind, PlayerInventory, RuntimeLevel, SkillLevel,
    doom_thing_appearance,
};
use redlink_resources::LumpName;

use super::intermission_stats::StatsCount;
use super::{CampaignTransition, Session};
use crate::map_progression::{self, MapExitRoute};
use crate::screen::ScreenPicture;
use crate::ui::ScreenUi;

const SHOW_NEXT_LOCATION_SECONDS: f32 = 4.0;
const NO_STATE_SECONDS: f32 = 10.0 / 35.0;
const NUMBERED_FINALE_BUTTON_DELAY: f32 = 50.0 / 35.0;

pub(super) enum SessionState {
    Playing,
    Intermission(Box<IntermissionState>),
    Title(Box<super::title::TitleState>),
}

/// The screens whose changes the original wipes between. Source:
/// `gamestate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GameScreen {
    Title,
    Level,
    Intermission,
    Finale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntermissionStage {
    Stats,
    ShowNextLocation,
    NoState,
    Finale,
    Endgame,
    Loading,
}

pub(super) struct IntermissionState {
    route: MapExitRoute,
    map_naming_scheme: MapNamingScheme,
    skill: SkillLevel,
    inventory: PlayerInventory,
    keys: [[bool; 2]; 3],
    stage: IntermissionStage,
    stage_elapsed: f32,
    pub(super) ui: ScreenUi,
    /// The map just finished.
    map: LumpName,
    stats: StatsCount,
    backdrop: Option<ScreenPicture>,
    finale_backdrop: Option<ScreenPicture>,
}

impl Session {
    pub(super) fn game_screen(&self) -> GameScreen {
        match &self.state {
            SessionState::Playing => GameScreen::Level,
            SessionState::Title(_) => GameScreen::Title,
            SessionState::Intermission(state) => match state.stage {
                IntermissionStage::Finale | IntermissionStage::Endgame => {
                    GameScreen::Finale
                }
                _ => GameScreen::Intermission,
            },
        }
    }

    pub(super) fn start_campaign(&mut self, exit: ExitKind) {
        let (
            Some(resources),
            Some(map_name),
            Some(edition),
            Some(map_naming_scheme),
            Some(runtime),
        ) = (
            &self.resources,
            self.map_name,
            self.edition,
            self.map_naming_scheme,
            &self.runtime,
        )
        else {
            return;
        };
        let Some(route) = map_progression::resolve_map_exit_route(
            resources,
            map_naming_scheme,
            map_name,
            exit,
        ) else {
            tracing::warn!(?map_name, ?exit, "no campaign route is available");
            return;
        };
        let (skill, inventory, keys, tics) = runtime.campaign_state();
        let percents = runtime.player().map_or([0; 3], |(level, _)| {
            [
                kill_percent(level),
                item_completion_percent(level),
                secret_percent(level),
            ]
        });
        let stats = StatsCount::new(
            percents,
            tics / 35,
            redlink_definitions::par_seconds(map_name.as_str()).map(u32::from),
        );
        let backdrop_name = map_progression::intermission_background(
            map_naming_scheme,
            map_name,
        );
        let backdrop = backdrop_name
            .and_then(|name| self.screen_pictures.as_ref()?.get(name));
        if backdrop.is_none() {
            tracing::warn!(
                ?map_name,
                ?backdrop_name,
                "campaign intermission background is unavailable"
            );
        }
        let finale_backdrop = map_progression::finale_picture(
            edition,
            map_naming_scheme,
            map_name,
        )
        .and_then(|name| self.screen_pictures.as_ref()?.get(name))
        .or(backdrop);
        let direct_finale = map_naming_scheme == MapNamingScheme::Episodes
            && map_name.as_str().ends_with("M8");
        let stage = if direct_finale {
            IntermissionStage::Finale
        } else {
            IntermissionStage::Stats
        };
        let ui = if direct_finale {
            self.build_finale_ui(finale_backdrop, false)
        } else {
            self.build_stats_ui(map_name, &stats, backdrop)
        };
        let Some(ui) = ui else { return };
        self.state = SessionState::Intermission(Box::new(IntermissionState {
            route,
            map_naming_scheme,
            skill,
            inventory,
            keys,
            stage,
            stage_elapsed: 0.0,
            ui,
            map: map_name,
            stats,
            backdrop,
            finale_backdrop,
        }));
        tracing::info!(
            ?map_name,
            ?exit,
            ?route,
            "campaign intermission started"
        );
    }

    pub(super) fn advance_intermission(&mut self, button: bool, elapsed: f32) {
        let SessionState::Intermission(mut state) =
            std::mem::replace(&mut self.state, SessionState::Playing)
        else {
            return;
        };
        let elapsed = if elapsed.is_finite() { elapsed.max(0.0) } else { 0.0 };
        state.stage_elapsed += elapsed;
        match state.stage {
            IntermissionStage::Stats if !state.stats.done() => {
                if button {
                    state.stats.finish();
                }
                if (button | state.stats.advance(elapsed))
                    && let Some(ui) = self.build_stats_ui(
                        state.map,
                        &state.stats,
                        state.backdrop,
                    )
                {
                    state.ui = ui;
                }
            }
            IntermissionStage::Stats if button => {
                tracing::info!("intermission stats advanced by Attack/Use");
                state.stage = IntermissionStage::ShowNextLocation;
                state.stage_elapsed = 0.0;
                if let Some(ui) = self.build_next_location_ui(
                    state.route.destination,
                    state.backdrop,
                ) {
                    state.ui = ui;
                }
            }
            IntermissionStage::ShowNextLocation
                if button
                    || state.stage_elapsed >= SHOW_NEXT_LOCATION_SECONDS =>
            {
                tracing::info!(
                    button,
                    elapsed = state.stage_elapsed,
                    "intermission next-location page advanced"
                );
                state.stage = IntermissionStage::NoState;
                state.stage_elapsed = 0.0;
            }
            IntermissionStage::NoState
                if state.stage_elapsed >= NO_STATE_SECONDS =>
            {
                if state.route.finale_before_destination {
                    state.stage = IntermissionStage::Finale;
                    state.stage_elapsed = 0.0;
                    if let Some(ui) =
                        self.build_finale_ui(state.finale_backdrop, false)
                    {
                        state.ui = ui;
                    }
                } else if let Some(destination) = state.route.destination {
                    self.queue_campaign_transition(
                        destination,
                        state.skill,
                        state.inventory,
                        state.keys,
                    );
                    state.stage = IntermissionStage::Loading;
                    state.stage_elapsed = 0.0;
                } else {
                    state.stage = IntermissionStage::Endgame;
                    state.stage_elapsed = 0.0;
                }
            }
            IntermissionStage::Finale
                if state.map_naming_scheme == MapNamingScheme::Numbered
                    && state.stage_elapsed >= NUMBERED_FINALE_BUTTON_DELAY
                    && button =>
            {
                if let Some(destination) = state.route.destination {
                    self.queue_campaign_transition(
                        destination,
                        state.skill,
                        state.inventory,
                        state.keys,
                    );
                    state.stage = IntermissionStage::Loading;
                    state.stage_elapsed = 0.0;
                } else {
                    state.stage = IntermissionStage::Endgame;
                    state.stage_elapsed = 0.0;
                    if let Some(ui) =
                        self.build_finale_ui(state.finale_backdrop, true)
                    {
                        state.ui = ui;
                    }
                }
            }
            _ => {}
        }
        self.state = SessionState::Intermission(state);
    }

    fn queue_campaign_transition(
        &mut self,
        destination: LumpName,
        skill: SkillLevel,
        inventory: PlayerInventory,
        keys: [[bool; 2]; 3],
    ) {
        if let Some(resources) = &self.resources {
            tracing::info!(?destination, "campaign map transition queued");
            self.pending_campaign = Some(CampaignTransition {
                resources: Arc::clone(resources),
                map: destination,
                skill,
                player_state: Some((inventory, keys)),
                no_monsters: self.no_monsters,
                show_loading_message: false,
            });
        }
    }
}

fn item_completion_percent(level: &RuntimeLevel) -> u32 {
    let (total, collected) = level
        .things()
        .filter(|thing| {
            level.thing_spawned(thing.id)
                && doom_thing_appearance(thing.type_id).is_some_and(
                    |appearance| appearance.kind == DoomThingKind::Pickup,
                )
        })
        .fold((0_u32, 0_u32), |(total, collected), thing| {
            (total + 1, collected + u32::from(level.thing_collected(thing.id)))
        });
    collected.saturating_mul(100).checked_div(total).unwrap_or_default()
}

/// Classic intermission secret percentage; zero when the map has none.
fn secret_percent(level: &RuntimeLevel) -> u32 {
    let (found, total) = level.secret_totals();
    found.saturating_mul(100).checked_div(total).unwrap_or_default()
}

/// Classic intermission kill percentage; zero when nothing counts.
fn kill_percent(level: &RuntimeLevel) -> u32 {
    let (killed, total) = level.kill_totals();
    killed.saturating_mul(100).checked_div(total).unwrap_or_default()
}
