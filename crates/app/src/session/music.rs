//! Chooses the music of the screen shown.

use std::collections::BTreeMap;
use std::sync::Arc;

use redlink_definitions::MapNamingScheme;
use redlink_engine::{LineAction, MusicChange, RuntimeLevel};
use redlink_resources::{
    DecodedMap, LumpName, Namespace, ResourceId, ResourceStore,
};
use serde::{Deserialize, Serialize};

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

/// A song that plays in place of the level's own.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct LevelSong {
    /// Its lump, under the name a DeHackEd patch gives it.
    pub(crate) lump: LumpName,
    pub(crate) looping: bool,
}

/// The songs that lines name in place of the upper and lower texture of their
/// front side.
#[derive(Debug, Default)]
pub(crate) struct LineSongs(BTreeMap<usize, [Option<LumpName>; 2]>);

impl LineSongs {
    pub(crate) fn collect(map: &DecodedMap, level: &RuntimeLevel) -> Self {
        let sides: Vec<_> = map.sidedefs().collect();
        let songs = level.lines().enumerate().filter_map(|(index, line)| {
            let LineAction::ChangeMusic(_) = line.special.action else {
                return None;
            };
            let side = sides.get(line.front_sidedef?)?;
            Some((index, [side.upper, side.lower]))
        });
        Self(songs.collect())
    }

    /// The song that plays after `change`, where `current` does now and none
    /// is the level's own. A name without a lump changes nothing.
    fn after(
        &self,
        change: MusicChange,
        current: Option<LevelSong>,
        resources: &ResourceStore,
    ) -> Option<LevelSong> {
        let [upper, lower] =
            self.0.get(&change.line).copied().unwrap_or_default();
        let name = if change.from_front { upper } else { lower };
        let Some(lump) = name else {
            return if change.change.resets { None } else { current };
        };
        if resources.find(Namespace::Global, lump).is_none() {
            return current;
        }
        Some(LevelSong { lump, looping: change.change.looping })
    }
}

impl Session {
    /// Plays the song of a line that was set off, if it names one.
    pub(super) fn change_music(&mut self, change: MusicChange) {
        if let Some(resources) = &self.resources {
            self.song = self.line_songs.after(change, self.song, resources);
        }
    }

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
                let chosen = self.song.and_then(|song| {
                    let id = resources.find(Namespace::Global, song.lump)?;
                    Some((id, song.looping))
                });
                if let Some((id, song_loops)) = chosen {
                    looping = song_loops;
                    id
                } else {
                    resources.find_level_music(self.map_name?)?
                }
            }
            screen => {
                let bunny_scroll = match &self.state {
                    SessionState::Intermission(state) => state.bunny_scroll(),
                    SessionState::Title(state) => {
                        start = state.music_starts();
                        if state.is_own() {
                            let song = state.song()?;
                            let id = resources.find(Namespace::Global, song)?;
                            return Some(MusicSelection {
                                store: resources,
                                id,
                                looping: false,
                                start,
                            });
                        }
                        false
                    }
                    SessionState::Playing => false,
                };
                let own = match &self.state {
                    SessionState::Intermission(state) => state.own_ending(),
                    _ => None,
                };
                if let Some(own) = own
                    && let Some(id) =
                        resources.find(Namespace::Global, own.music)
                {
                    return Some(MusicSelection {
                        store: resources,
                        id,
                        looping: own.music_loops,
                        start,
                    });
                }
                let page_song = match &self.state {
                    SessionState::Intermission(state) => state.page_song(),
                    _ => None,
                };
                if let Some(id) = page_song
                    .and_then(|it| resources.find(Namespace::Global, it))
                {
                    return Some(MusicSelection {
                        store: resources,
                        id,
                        looping,
                        start,
                    });
                }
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
) -> Option<LevelSong> {
    let name = redlink_definitions::classic_cheat_music(scheme, first, second)?;
    let name = LumpName::parse(name).ok()?;
    resources.find_music(name, false)?;
    let lump = resources.game_definitions().music_lump(name);
    Some(LevelSong { lump, looping: true })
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
