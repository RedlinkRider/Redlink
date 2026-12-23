//! What a session keeps in a saved game, and goes on from after loading.

use std::sync::Arc;

use redlink_engine::SavedWorld;
use redlink_resources::{LumpName, ResourceStore};
use serde::{Deserialize, Serialize};

use super::{CampaignTransition, Session};

/// What play has changed since the map was loaded.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct SavedPlay {
    pub(crate) session: SavedSession,
    pub(crate) world: SavedWorld,
}

/// What a session knows beside its world.
#[derive(Debug, Default, Deserialize, Serialize)]
pub(crate) struct SavedSession {
    /// Source: `didsecret`.
    pub(crate) did_secret: bool,
    /// How far the player looks up, in radians.
    pub(crate) view_pitch: f32,
    /// The lines the automap has shown. Source: `ML_MAPPED`.
    pub(crate) mapped_lines: Vec<usize>,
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
            did_secret: play.session.did_secret,
            saved: Some(play),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Session {
    /// The level in progress, or `None` outside a level.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the quicksave keys come next")
    )]
    pub(crate) fn save_play(&self) -> Option<SavedPlay> {
        let runtime = self.runtime.as_ref()?;
        let automap = self.automap.as_ref();
        Some(SavedPlay {
            session: SavedSession {
                did_secret: self.did_secret,
                view_pitch: runtime.view_pitch(),
                mapped_lines: automap
                    .map_or_else(Vec::new, |automap| automap.mapped_lines()),
            },
            world: runtime.save(),
        })
    }
}
