//! The intermission and finale on screen: the engine runs them, and the app
//! draws the page they show and loads the map they lead to.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use redlink_definitions::FinaleDefinition;
use redlink_engine::{
    ExitKind, FinalePage, InterlevelFacts, InterlevelPage, Intermission,
    IntermissionInput, IntermissionMap, IntermissionPage, LevelOptions,
    PlayerInventory, SkillLevel,
};
use redlink_render::ViewPalette;
use redlink_resources::{LumpName, Namespace, ResourceStore, Translucency};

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

    /// The ending of a WAD's own that shows now.
    pub(super) fn own_ending(&self) -> Option<&'static FinaleDefinition> {
        self.pictures.own_ending.filter(|_| match self.intermission.page() {
            IntermissionPage::Finale(page) => {
                !matches!(page, FinalePage::Text(_))
            }
            _ => false,
        })
    }

    /// The song that a WAD gives the page between maps that shows now.
    pub(super) fn page_song(&self) -> Option<LumpName> {
        let [tallies, entering] = self.pictures.songs;
        match self.intermission.page() {
            IntermissionPage::Stats(_) => tallies,
            IntermissionPage::NextLocation { .. } => entering,
            IntermissionPage::Finale(_) => None,
        }
    }

    /// The palette that the map just finished names for the picture or the
    /// bunny of its ending, while that shows. Source: `endpalette` in
    /// `UMAPINFO`.
    pub(super) fn ending_palette(&self) -> Option<&ViewPalette> {
        let page = self.intermission.page();
        let shows = matches!(
            page,
            IntermissionPage::Finale(
                FinalePage::Art | FinalePage::BunnyScroll(_)
            )
        );
        self.pictures.ending_palette.as_ref().filter(|_| shows)
    }

    pub(super) fn bunny_scroll(&self) -> bool {
        matches!(
            self.intermission.page(),
            IntermissionPage::Finale(FinalePage::BunnyScroll(_))
        )
    }
}

struct IntermissionPictures {
    /// Behind the tallies, and behind the page that names the next map.
    tallies: PageBackground,
    entering: PageBackground,
    /// The songs of these two, where a WAD has animated ones.
    songs: [Option<LumpName>; 2],
    story_backdrop: Option<StoryBackdrop>,
    finale_art: Option<ScreenPicture>,
    own_ending: Option<&'static FinaleDefinition>,
    ending_palette: Option<ViewPalette>,
    /// How the frames of a WAD's own cast mix with what is behind them.
    mixing: HashMap<LumpName, Translucency>,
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
    /// One with animations of the WAD's own.
    Animated(ScreenPicture),
}

/// What is drawn behind a page between levels.
#[derive(Clone, Copy)]
pub(super) struct PageArt<'a> {
    pub(super) background: Option<ScreenPicture>,
    pub(super) episode_map: Option<&'a IntermissionMap>,
    pub(super) interlevel: Option<&'a InterlevelPage>,
}

impl PageBackground {
    /// The picture and what moves on it now.
    fn art(self, intermission: &Intermission) -> PageArt<'_> {
        let (background, episode_map, interlevel) = match self {
            Self::Classic(picture) => {
                (picture, intermission.episode_map(), None)
            }
            Self::Own(picture) => (Some(picture), None, None),
            Self::Animated(picture) => {
                (Some(picture), None, intermission.interlevel())
            }
        };
        PageArt { background, episode_map, interlevel }
    }
}

/// The first palette of the lump `name`, with the light levels of the game.
fn named_palette(
    resources: &ResourceStore,
    name: LumpName,
) -> Option<ViewPalette> {
    let Some(lump) = resources.find(Namespace::Global, name) else {
        tracing::warn!(%name, "the palette of an ending is missing");
        return None;
    };
    let palettes = resources.decode_palette_set(lump).and_then(|palettes| {
        let colormaps = resources.decode_game_colormaps()?;
        Ok(ViewPalette::all(&palettes, &colormaps))
    });
    match palettes {
        Ok(palettes) => palettes.into_iter().next(),
        Err(error) => {
            tracing::warn!(%name, %error, "the palette of an ending is broken");
            None
        }
    }
}

/// Measures the mixing tables that the frames of a cast name.
fn mixing_tables(
    resources: &ResourceStore,
    ending: &FinaleDefinition,
) -> HashMap<LumpName, Translucency> {
    let Ok((_, palette)) = resources.decode_game_palettes() else {
        return HashMap::new();
    };
    let names: HashSet<_> = map_progression::cast_frames(ending)
        .filter_map(|frame| frame.transparency)
        .collect();
    names
        .into_iter()
        .filter_map(|it| Some((it, resources.translucency(it, &palette)?)))
        .collect()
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
        self.progress.did_secret |= route.secret_exit;
        self.progress.finished_maps.insert(map);
        let did_secret = self.progress.did_secret;
        let (skill, inventory, level_tics) = runtime.campaign_state();
        let mission = map_progression::game_mission(resources, naming_scheme);
        let mut intermission = Intermission::new(&IntermissionInput {
            map,
            naming_scheme,
            mission,
            route,
            level,
            level_tics,
            did_secret,
        });
        // Rebirth on the next map clears the player, the secret exit with it.
        self.progress.did_secret &= body.is_alive();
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
        let mut pages = [
            page(map_progression::exit_picture(game, map)),
            page(route.destination.map_or_else(
                || map_progression::exit_picture(game, map),
                |next| map_progression::enter_picture(game, map, next),
            )),
        ];
        let next = route.destination;
        let animations = [
            map_progression::exit_animation(game, map),
            next.and_then(|it| map_progression::enter_animation(game, it)),
        ];
        let secret_visited = did_secret
            || self
                .progress
                .finished_maps
                .iter()
                .any(|&it| map_progression::is_secret_map(game, it));
        let animate = |name: Option<LumpName>, map, entering, page: &mut _| {
            let name = name?;
            let facts = InterlevelFacts {
                map,
                entering,
                secret_map: map
                    .is_some_and(|it| map_progression::is_secret_map(game, it)),
                secret_visited,
                finished_maps: &self.progress.finished_maps,
            };
            let seed = u64::from(level_tics) + u64::from(entering);
            let (picture, running) =
                self.animated_page(name, &facts, seed).unzip();
            *page = picture.map_or(
                PageBackground::Classic(background),
                PageBackground::Animated,
            );
            running
        };
        let [exit, enter] = animations;
        let [tallies, entering] = &mut pages;
        let running = [
            animate(exit, Some(map), false, tallies),
            animate(enter, next, true, entering),
        ];
        let [ran_exit, ran_enter] = running.each_ref().map(Option::is_some);
        let songs = [exit.filter(|_| ran_exit), enter.filter(|_| ran_enter)]
            .map(|name| Some(resources.interlevel(name?)?.music));
        intermission.set_interlevels(running);
        let [tallies, entering] = pages;
        let pictures = IntermissionPictures {
            tallies,
            entering,
            songs,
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
            own_ending: route.own_ending(),
            ending_palette: game
                .map_entry(map.as_str())
                .filter(|_| route.own_ending().is_none())
                .and_then(|entry| entry.ending_palette)
                .and_then(|name| named_palette(resources, name)),
            mixing: route
                .own_ending()
                .map(|ending| mixing_tables(resources, ending))
                .unwrap_or_default(),
        };
        let Some(ui) = self.build_page_ui(&intermission, map, &pictures) else {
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

    /// The background and the animations of a WAD's page, unless the lump
    /// `name` cannot be used.
    fn animated_page(
        &self,
        name: LumpName,
        facts: &InterlevelFacts<'_>,
        seed: u64,
    ) -> Option<(ScreenPicture, InterlevelPage)> {
        let page = self.resources.as_ref()?.interlevel(name)?;
        let picture = self.screen_pictures.as_ref()?.get(page.background)?;
        Some((picture, InterlevelPage::new(page, facts, seed)))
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
                progress: self.progress.clone(),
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
            self.build_page_ui(&state.intermission, state.map, &state.pictures);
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
        pictures: &IntermissionPictures,
    ) -> Option<ScreenUi> {
        let &IntermissionPictures {
            tallies,
            entering,
            story_backdrop,
            finale_art,
            own_ending,
            ref mixing,
            ..
        } = pictures;
        match intermission.page() {
            IntermissionPage::Stats(stats) => {
                self.build_stats_ui(finished, stats, tallies.art(intermission))
            }
            IntermissionPage::NextLocation { destination, pointer_on } => {
                let art = entering.art(intermission);
                self.build_next_location_ui(destination, art, pointer_on)
            }
            IntermissionPage::Finale(page) => match page {
                FinalePage::Text(text) => self.build_story_ui(
                    story_backdrop,
                    intermission.story(),
                    text,
                ),
                FinalePage::Art => self.build_finale_ui(finale_art, false),
                FinalePage::BunnyScroll(tics) => {
                    self.build_bunny_ui(own_ending, tics)
                }
                FinalePage::Cast(cast) => self.build_cast_ui(cast),
                FinalePage::OwnCast(name, frame) => {
                    let table = frame.transparency;
                    let shares = table.and_then(|it| mixing.get(&it).copied());
                    self.build_own_cast_ui(finale_art, name, frame, shares)
                }
                FinalePage::TheEnd => self.build_finale_ui(finale_art, true),
            },
        }
    }
}
