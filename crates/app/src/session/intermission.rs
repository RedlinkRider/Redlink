//! The intermission and finale on screen: the engine runs them, and the app
//! draws the page they show and loads the map they lead to.

use std::sync::Arc;

use redlink_engine::{
    ExitKind, FinalePage, Intermission, IntermissionInput, IntermissionMap,
    IntermissionPage, LevelOptions, PlayerInventory, SkillLevel,
};
use redlink_resources::{LumpName, Namespace};

use super::{CampaignTransition, Session};
use crate::map_progression;
use crate::screen::ScreenPicture;
use crate::ui::ScreenUi;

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

pub(super) struct IntermissionState {
    intermission: Intermission,
    pub(super) ui: ScreenUi,
    /// The map just finished.
    map: LumpName,
    pictures: IntermissionPictures,
    /// What the player takes to the next map.
    skill: SkillLevel,
    inventory: PlayerInventory,
}

impl IntermissionState {
    /// The map just finished.
    pub(super) const fn finished_map(&self) -> LumpName {
        self.map
    }

    pub(super) fn bunny_scroll(&self) -> bool {
        matches!(
            self.intermission.page(),
            IntermissionPage::Finale(FinalePage::BunnyScroll(_))
        )
    }
}

#[derive(Clone, Copy)]
struct IntermissionPictures {
    /// Behind the tallies, and behind the page that names the next map.
    tallies: PageBackground,
    entering: PageBackground,
    story_backdrop: Option<StoryBackdrop>,
    finale_art: Option<ScreenPicture>,
}

/// What is behind a story.
#[derive(Clone, Copy)]
pub(super) enum StoryBackdrop {
    /// A flat, tiled over the screen.
    Flat(ScreenPicture),
    /// A picture as large as the page.
    Picture(ScreenPicture),
}

/// What is behind a page between levels.
#[derive(Clone, Copy)]
enum PageBackground {
    /// The original's, with the animations and marks of an episode's map.
    Classic(Option<ScreenPicture>),
    /// A picture of a WAD's own.
    Own(ScreenPicture),
}

impl PageBackground {
    /// The picture, and the episode's map if it shows on it.
    fn with_map(
        self,
        map: Option<&IntermissionMap>,
    ) -> (Option<ScreenPicture>, Option<&IntermissionMap>) {
        match self {
            Self::Classic(picture) => (picture, map),
            Self::Own(picture) => (Some(picture), None),
        }
    }
}

impl Session {
    pub(super) fn game_screen(&self) -> GameScreen {
        match &self.state {
            SessionState::Playing => GameScreen::Level,
            SessionState::Title(_) => GameScreen::Title,
            SessionState::Intermission(state) => {
                match state.intermission.page() {
                    IntermissionPage::Stats(_)
                    | IntermissionPage::NextLocation { .. } => {
                        GameScreen::Intermission
                    }
                    IntermissionPage::Finale(page) => match page {
                        FinalePage::Text(_) | FinalePage::TheEnd => {
                            GameScreen::Finale
                        }
                        FinalePage::Art | FinalePage::BunnyScroll(_) => {
                            GameScreen::FinaleArt
                        }
                        FinalePage::Cast(_) | FinalePage::OwnCast(..) => {
                            GameScreen::Cast
                        }
                    },
                }
            }
        }
    }

    pub(super) fn start_campaign(&mut self, exit: ExitKind) {
        let (
            Some(resources),
            Some(map),
            Some(edition),
            Some(naming_scheme),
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
        let Some((level, body)) = runtime.player() else { return };
        let route = map_progression::map_exit_route(
            resources,
            naming_scheme,
            map,
            exit,
        );
        self.did_secret |= route.secret_exit;
        let (skill, inventory, level_tics) = runtime.campaign_state();
        let mission = map_progression::game_mission(resources, naming_scheme);
        let intermission = Intermission::new(&IntermissionInput {
            map,
            naming_scheme,
            mission,
            route,
            level,
            level_tics,
            did_secret: self.did_secret,
        });
        // Rebirth on the next map clears the player, the secret exit with it.
        self.did_secret &= body.is_alive();
        let picture = |name| self.screen_pictures.as_ref()?.get(name);
        let background =
            map_progression::intermission_background(naming_scheme, map)
                .and_then(picture);
        if background.is_none() {
            tracing::warn!(?map, "the intermission background is unavailable");
        }
        let page = |name: Option<LumpName>| {
            name.and_then(picture).map_or(
                PageBackground::Classic(background),
                PageBackground::Own,
            )
        };
        let game = self.definitions();
        let pictures = IntermissionPictures {
            tallies: page(map_progression::exit_picture(game, map)),
            entering: page(route.destination.map_or_else(
                || map_progression::exit_picture(game, map),
                |next| map_progression::enter_picture(game, map, next),
            )),
            story_backdrop: map_progression::story_backdrop(game, mission, map)
                .and_then(|name| {
                    let picture = picture(name)?;
                    let flat = resources.find(Namespace::Flats, name).is_some()
                        || resources.find(Namespace::Global, name).is_none();
                    Some(if flat {
                        StoryBackdrop::Flat(picture)
                    } else {
                        StoryBackdrop::Picture(picture)
                    })
                }),
            finale_art: route
                .ending
                .and_then(|ending| {
                    map_progression::finale_picture(
                        edition,
                        naming_scheme,
                        map,
                        ending,
                    )
                })
                .and_then(picture)
                .or(background),
        };
        let Some(ui) = self.build_page_ui(&intermission, map, pictures) else {
            return;
        };
        self.state = SessionState::Intermission(Box::new(IntermissionState {
            intermission,
            ui,
            map,
            pictures,
            skill,
            inventory,
        }));
        tracing::info!(?map, ?exit, ?route, "campaign intermission started");
    }

    pub(super) fn advance_intermission(&mut self, button: bool, elapsed: f32) {
        let SessionState::Intermission(state) = &mut self.state else {
            return;
        };
        let outcome = state.intermission.advance(f64::from(elapsed), button);
        if let Some(sound) = outcome.sound {
            self.presentation_sounds.push(sound);
        }
        if let Some(map) = outcome.next_map
            && let Some(resources) = &self.resources
        {
            tracing::info!(?map, "campaign map transition queued");
            self.pending_campaign = Some(CampaignTransition {
                resources: Arc::clone(resources),
                map,
                options: LevelOptions {
                    skill: state.skill,
                    ..self.level_options
                },
                inventory: Some(state.inventory),
                show_loading_message: false,
                did_secret: self.did_secret,
                saved: None,
            });
        }
        if outcome.page_changed {
            self.rebuild_page();
        }
    }

    fn rebuild_page(&mut self) {
        let SessionState::Intermission(state) = &self.state else { return };
        let ui =
            self.build_page_ui(&state.intermission, state.map, state.pictures);
        if let (Some(ui), SessionState::Intermission(state)) =
            (ui, &mut self.state)
        {
            state.ui = ui;
        }
    }

    fn build_page_ui(
        &self,
        intermission: &Intermission,
        finished: LumpName,
        pictures: IntermissionPictures,
    ) -> Option<ScreenUi> {
        let IntermissionPictures {
            tallies,
            entering,
            story_backdrop,
            finale_art,
        } = pictures;
        let episode_map = intermission.episode_map();
        match intermission.page() {
            IntermissionPage::Stats(stats) => {
                let (background, map) = tallies.with_map(episode_map);
                self.build_stats_ui(finished, stats, background, map)
            }
            IntermissionPage::NextLocation { destination, pointer_on } => {
                let (background, map) = entering.with_map(episode_map);
                self.build_next_location_ui(
                    destination,
                    background,
                    map,
                    pointer_on,
                )
            }
            IntermissionPage::Finale(page) => match page {
                FinalePage::Text(text) => self.build_story_ui(
                    story_backdrop,
                    intermission.story(),
                    text,
                ),
                FinalePage::Art | FinalePage::OwnCast(..) => {
                    self.build_finale_ui(finale_art, false)
                }
                FinalePage::BunnyScroll(tics) => self.build_bunny_ui(tics),
                FinalePage::Cast(cast) => self.build_cast_ui(cast),
                FinalePage::TheEnd => self.build_finale_ui(finale_art, true),
            },
        }
    }
}
