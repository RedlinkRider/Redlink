use std::sync::Arc;

use redlink_definitions::MapNamingScheme;
use redlink_resources::{LumpName, ResourceId, ResourceStore};

use super::Session;
use super::intermission::{GameScreen, SessionState};

impl Session {
    /// Resolves the mounted music lump for the current screen. The returned
    /// store keeps the resource ID tied to the mount that issued it.
    pub(crate) fn selected_music(
        &self,
        opl_intro: bool,
    ) -> Option<(Arc<ResourceStore>, ResourceId)> {
        let resources = Arc::clone(self.resources.as_ref()?);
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
                    _ => false,
                };
                let track = screen_track(
                    screen,
                    self.map_naming_scheme?,
                    bunny_scroll,
                )?;
                find_named_track(&resources, track, opl_intro)?
            }
        };
        Some((resources, id))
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
