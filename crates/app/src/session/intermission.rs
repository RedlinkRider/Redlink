use std::sync::Arc;

use redlink_definitions::{GameMission, MapNamingScheme};
use redlink_engine::{
    DoomThingKind, ExitKind, PlayerInventory, RuntimeLevel, SkillLevel,
    doom_thing_appearance,
};
use redlink_resources::LumpName;

use super::cast::CastCall;
use super::intermission_map::IntermissionMap;
use super::intermission_stats::StatsCount;
use super::{CampaignTransition, Session};
use crate::map_progression::{self, MapExitRoute};
use crate::screen::ScreenPicture;
use crate::ui::ScreenUi;

const SHOW_NEXT_LOCATION_SECONDS: f32 = 4.0;
const NO_STATE_SECONDS: f32 = 10.0 / 35.0;
const NUMBERED_FINALE_BUTTON_DELAY: f32 = 50.0 / 35.0;
/// Tics per typed character, and how long Doom's text stands once typed.
/// Source: `TEXTSPEED`, `TEXTWAIT`.
pub(super) const FINALE_TEXT_TICS: u32 = 3;
const FINALE_TEXT_WAIT: u32 = 250;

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
    /// Doom's end art, which the original wipes to from the text by
    /// forcing `wipegamestate`.
    FinaleArt,
    /// Doom II's cast call, wiped to likewise.
    Cast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntermissionStage {
    Stats,
    ShowNextLocation,
    NoState,
    /// The story text, typed over a flat.
    Finale,
    /// Doom's end picture or bunny scroll after the text.
    FinaleArt,
    Cast,
    Endgame,
    Loading,
}

pub(super) struct IntermissionState {
    route: MapExitRoute,
    map_naming_scheme: MapNamingScheme,
    /// The game whose strings the finale and cast call show.
    mission: GameMission,
    skill: SkillLevel,
    inventory: PlayerInventory,
    keys: [[bool; 2]; 3],
    stage: IntermissionStage,
    stage_elapsed: f32,
    pub(super) ui: ScreenUi,
    /// The map just finished.
    map: LumpName,
    stats: StatsCount,
    /// Doom's episode map, animated behind the stats and the next level.
    episode_map: Option<IntermissionMap>,
    backdrop: Option<ScreenPicture>,
    finale_backdrop: Option<ScreenPicture>,
    finale: FinalePage,
    cast: Option<CastCall>,
}

/// A finale's story text and the flat it is typed over.
pub(super) struct FinalePage {
    pub(super) flat: Option<ScreenPicture>,
    pub(super) text: &'static str,
}

impl IntermissionState {
    /// Tics into the current stage. Source: `finalecount`.
    fn stage_tics(&self) -> u32 {
        (self.stage_elapsed * 35.0) as u32
    }

    /// Whether the "you are here" pointer shows: it blinks on the next
    /// location page. Source: `snl_pointeron`, `WI_updateShowNextLoc`.
    fn pointer_on(&self) -> bool {
        match self.stage {
            IntermissionStage::ShowNextLocation => {
                let tics = (self.stage_elapsed * 35.0) as u32;
                let count = (SHOW_NEXT_LOCATION_SECONDS * 35.0) as u32;
                tics > 0 && count.saturating_sub(tics) & 31 < 20
            }
            _ => true,
        }
    }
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
                IntermissionStage::FinaleArt => GameScreen::FinaleArt,
                IntermissionStage::Cast => GameScreen::Cast,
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
        self.did_secret |= route.secret_exit;
        let episode_map = IntermissionMap::new(
            map_name.as_str(),
            route.destination.as_ref().map(LumpName::as_str),
            self.did_secret,
            u64::from(tics),
        );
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
        let mission =
            map_progression::game_mission(resources, map_naming_scheme);
        let finale_text =
            redlink_definitions::finale_text(map_name.as_str(), mission);
        let finale = FinalePage {
            flat: finale_text.as_ref().and_then(|text| self.picture(text.flat)),
            text: finale_text
                .and_then(|text| mission.string(&text.text))
                .unwrap_or_default(),
        };
        let direct_finale = map_naming_scheme == MapNamingScheme::Episodes
            && map_name.as_str().ends_with("M8");
        let stage = if direct_finale {
            IntermissionStage::Finale
        } else {
            IntermissionStage::Stats
        };
        let ui = if direct_finale {
            self.build_finale_text_ui(&finale, 0)
        } else {
            self.build_stats_ui(
                map_name,
                &stats,
                backdrop,
                episode_map.as_ref(),
            )
        };
        let Some(ui) = ui else { return };
        self.state = SessionState::Intermission(Box::new(IntermissionState {
            route,
            map_naming_scheme,
            mission,
            skill,
            inventory,
            keys,
            stage,
            stage_elapsed: 0.0,
            ui,
            map: map_name,
            stats,
            episode_map,
            backdrop,
            finale_backdrop,
            finale,
            cast: None,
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
        let stage = state.stage;
        let pointer_on = state.pointer_on();
        let stage_tics = state.stage_tics();
        state.stage_elapsed += elapsed;
        let mut redraw = state.episode_map.as_mut().is_some_and(|map| {
            matches!(
                stage,
                IntermissionStage::Stats
                    | IntermissionStage::ShowNextLocation
                    | IntermissionStage::NoState
            ) && map.advance(elapsed)
        });
        match state.stage {
            IntermissionStage::Stats if !state.stats.done() => {
                if button {
                    state.stats.finish();
                }
                redraw |= button | state.stats.advance(elapsed);
            }
            IntermissionStage::Stats if button => {
                tracing::info!("intermission stats advanced by Attack/Use");
                state.stage = IntermissionStage::ShowNextLocation;
                state.stage_elapsed = 0.0;
                if let Some(map) = &mut state.episode_map {
                    map.restart(false);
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
            // Doom's text cannot be skipped; its art follows once the text
            // has stood for a while. Source: `F_Ticker`.
            IntermissionStage::Finale
                if state.map_naming_scheme == MapNamingScheme::Episodes
                    && state.stage_tics()
                        > state.finale.text.len() as u32 * FINALE_TEXT_TICS
                            + FINALE_TEXT_WAIT =>
            {
                state.stage = IntermissionStage::FinaleArt;
                state.stage_elapsed = 0.0;
            }
            IntermissionStage::Finale
                if state.map_naming_scheme == MapNamingScheme::Numbered
                    && state.stage_elapsed >= NUMBERED_FINALE_BUTTON_DELAY
                    && button =>
            {
                if state.map.as_str() == map_progression::CAST_MAP {
                    state.cast = CastCall::new(state.mission);
                    state.stage = IntermissionStage::Cast;
                    state.stage_elapsed = 0.0;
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
                    if let Some(ui) =
                        self.build_finale_ui(state.finale_backdrop, true)
                    {
                        state.ui = ui;
                    }
                }
            }
            IntermissionStage::Cast => {
                if let Some(cast) = &mut state.cast {
                    redraw |= button && cast.kill();
                    let tics = (state.stage_elapsed * 35.0) as u32;
                    redraw |= cast.advance_to(tics);
                }
            }
            _ => {}
        }
        let finale_moves = match state.stage {
            IntermissionStage::Finale => true,
            IntermissionStage::FinaleArt => {
                state.map.as_str() == map_progression::BUNNY_MAP
            }
            _ => false,
        };
        redraw |= finale_moves && state.stage_tics() != stage_tics;
        if (redraw || state.stage != stage || state.pointer_on() != pointer_on)
            && let Some(ui) = self.intermission_page_ui(&state)
        {
            state.ui = ui;
        }
        self.state = SessionState::Intermission(state);
    }

    /// The stats or next-location page as it stands; the finale pages are
    /// built when they start.
    fn intermission_page_ui(
        &self,
        state: &IntermissionState,
    ) -> Option<ScreenUi> {
        match state.stage {
            IntermissionStage::Stats => self.build_stats_ui(
                state.map,
                &state.stats,
                state.backdrop,
                state.episode_map.as_ref(),
            ),
            IntermissionStage::ShowNextLocation
            | IntermissionStage::NoState => self.build_next_location_ui(
                state.route.destination,
                state.backdrop,
                state.episode_map.as_ref(),
                state.pointer_on(),
            ),
            IntermissionStage::Finale => {
                self.build_finale_text_ui(&state.finale, state.stage_tics())
            }
            IntermissionStage::FinaleArt
                if state.map.as_str() == map_progression::BUNNY_MAP =>
            {
                self.build_bunny_ui(state.stage_tics())
            }
            IntermissionStage::FinaleArt => {
                self.build_finale_ui(state.finale_backdrop, false)
            }
            IntermissionStage::Cast => self.build_cast_ui(state.cast.as_ref()?),
            _ => None,
        }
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
                options: redlink_engine::LevelOptions {
                    skill,
                    ..self.level_options
                },
                player_state: Some((inventory, keys)),
                show_loading_message: false,
                did_secret: self.did_secret,
            });
        }
    }
}

/// Items picked up and items in the level, as classic `itemcount` and
/// `totalitems`.
pub(super) fn item_totals(level: &RuntimeLevel) -> (u32, u32) {
    level
        .things()
        .filter(|thing| {
            level.thing_spawned(thing.id)
                && doom_thing_appearance(thing.type_id).is_some_and(
                    |appearance| appearance.kind == DoomThingKind::Pickup,
                )
        })
        .fold((0, 0), |(collected, total), thing| {
            (collected + u32::from(level.thing_collected(thing.id)), total + 1)
        })
}

fn item_completion_percent(level: &RuntimeLevel) -> u32 {
    let (collected, total) = item_totals(level);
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
