//! What a session keeps in a saved game, and goes on from after loading.

use std::sync::Arc;

use redlink_engine::SavedWorld;
#[cfg(not(target_arch = "wasm32"))]
use redlink_resources::ResourceError;
use redlink_resources::{LumpName, ResourceStore};
use serde::{Deserialize, Serialize};

#[cfg(not(target_arch = "wasm32"))]
use super::Session;
use super::{CampaignTransition, LevelSong, Progress};
#[cfg(not(target_arch = "wasm32"))]
use crate::saved_game::{SavedGame, SavedMap};

/// What play has changed since the map was loaded.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct SavedPlay {
    pub(crate) session: SavedSession,
    pub(crate) world: SavedWorld,
}

/// What a session knows beside its world.
#[derive(Debug, Default, Deserialize, Serialize)]
pub(crate) struct SavedSession {
    #[serde(flatten)]
    pub(crate) progress: Progress,
    /// How far the player looks up, in radians.
    pub(crate) view_pitch: f32,
    /// The lines the automap has shown. Source: `ML_MAPPED`.
    pub(crate) mapped_lines: Vec<usize>,
    /// The song chosen in place of the level's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) song: Option<LevelSong>,
}

impl CampaignTransition {
    /// Loads `map` and goes on from `play`.
    pub(crate) fn to_saved(
        resources: Arc<ResourceStore>,
        map: LumpName,
        play: SavedPlay,
    ) -> Self {
        Self {
            resources,
            map,
            options: play.world.options(),
            inventory: None,
            show_loading_message: true,
            progress: play.session.progress.clone(),
            saved: Some(play),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Session {
    /// The game in progress with its map, or `None` outside a level.
    pub(crate) fn save_game(&self) -> Result<Option<SavedGame>, ResourceError> {
        let (Some(resources), Some(name), Some(play)) =
            (&self.resources, self.map_name, self.save_play())
        else {
            return Ok(None);
        };
        let map = SavedMap::identify(resources, name)?;
        Ok(Some(SavedGame::new(map, play)))
    }

    /// Has the campaign loader go on from `game`.
    pub(crate) fn load_game(&mut self, game: SavedGame) {
        self.pending_campaign = self.resources.as_ref().map(|resources| {
            CampaignTransition::to_saved(
                Arc::clone(resources),
                game.map.name,
                game.play,
            )
        });
    }

    /// The level in progress, or `None` outside a level.
    pub(crate) fn save_play(&self) -> Option<SavedPlay> {
        let runtime = self.runtime.as_ref()?;
        let automap = self.automap.as_ref();
        Some(SavedPlay {
            session: SavedSession {
                progress: self.progress.clone(),
                view_pitch: runtime.view_pitch(),
                mapped_lines: automap
                    .map_or_else(Vec::new, |automap| automap.mapped_lines()),
                song: self.song,
            },
            world: runtime.save(),
        })
    }
}
