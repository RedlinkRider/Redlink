//! Chooses the music of the screen shown.

use std::sync::Arc;

use redlink_definitions::MapNamingScheme;
use redlink_resources::{LumpName, Namespace, ResourceId, ResourceStore};

use super::Session;
use super::intermission::{GameScreen, SessionState};

/// The music the current screen plays.
pub(crate) struct MusicSelection {
    /// The store that issued `id`, which keeps the ID tied to its mount.
    pub(crate) store: Arc<ResourceStore>,
    pub(crate) id: ResourceId,
    /// Whether the track starts over when it ends. The title and bunny
    /// tracks play once. Source: `S_StartMusic` in `D_DoAdvanceDemo` and
    /// `F_Ticker`.
    pub(crate) looping: bool,
    /// Changes each time the screen starts the same track over.
    pub(crate) start: u32,
}

impl Session {
    /// Resolves the mounted music for the current screen.
    pub(crate) fn selected_music(
        &self,
        opl_intro: bool,
    ) -> Option<MusicSelection> {
        let resources = Arc::clone(self.resources.as_ref()?);
        let mut looping = true;
        let mut start = 0;
        let id = match self.game_screen() {
            GameScreen::Level => {
                if let Some(track) = self.music_override {
                    resources.find_music(track, false)?
                } else {
                    resources.find_level_music(self.map_name?)?
                }
            }
            screen => {
                let bunny_scroll = match &self.state {
                    SessionState::Intermission(state) => state.bunny_scroll(),
                    SessionState::Title(state) => {
                        start = state.music_starts();
                        false
                    }
                    SessionState::Playing => false,
                };
                looping = screen != GameScreen::Title && !bunny_scroll;
                if matches!(screen, GameScreen::Finale | GameScreen::FinaleArt)
                    && !bunny_scroll
                    && let Some(id) = self.story_music(&resources)
                {
                    return Some(MusicSelection {
                        store: resources,
                        id,
                        looping,
                        start,
                    });
                }
                let track = screen_track(
                    screen,
                    self.map_naming_scheme?,
                    bunny_scroll,
                )?;
                find_named_track(&resources, track, opl_intro)?
            }
        };
        Some(MusicSelection { store: resources, id, looping, start })
    }
}

impl Session {
    /// The song a WAD gives the story after the finished map, if it has it.
    /// Source: `intermusic`.
    fn story_music(&self, resources: &ResourceStore) -> Option<ResourceId> {
        let SessionState::Intermission(state) = &self.state else {
            return None;
        };
        let map = state.finished_map();
        let song = self.definitions().map_entry(map.as_str())?.story_music?;
        resources.find(Namespace::Global, song)
    }
}

pub(super) fn cheat_track(
    resources: &ResourceStore,
    scheme: MapNamingScheme,
    first: u8,
    second: u8,
) -> Option<LumpName> {
    let name = redlink_definitions::classic_cheat_music(scheme, first, second)?;
    let name = LumpName::parse(name).ok()?;
    resources.find_music(name, false).map(|_| name)
}

fn find_named_track(
    resources: &ResourceStore,
    track: &str,
    opl_intro: bool,
) -> Option<ResourceId> {
    resources.find_music(LumpName::parse(track).ok()?, opl_intro)
}

fn screen_track(
    screen: GameScreen,
    scheme: MapNamingScheme,
    bunny_scroll: bool,
) -> Option<&'static str> {
    match screen {
        GameScreen::Title => Some(match scheme {
            MapNamingScheme::Episodes => "D_INTRO",
            MapNamingScheme::Numbered => "D_DM2TTL",
        }),
        GameScreen::Level => None,
        GameScreen::Intermission => Some(match scheme {
            MapNamingScheme::Episodes => "D_INTER",
            MapNamingScheme::Numbered => "D_DM2INT",
        }),
        GameScreen::Finale | GameScreen::FinaleArt if bunny_scroll => {
            Some("D_BUNNY")
        }
        GameScreen::Finale | GameScreen::FinaleArt => Some(match scheme {
            MapNamingScheme::Episodes => "D_VICTOR",
            MapNamingScheme::Numbered => "D_READ_M",
        }),
        GameScreen::Cast => Some("D_EVIL"),
    }
}

#[cfg(test)]
mod tests;
