//! What a game remembers of the maps before the one being played.

use std::collections::BTreeSet;

use redlink_resources::LumpName;
use serde::{Deserialize, Serialize};

/// Goes from map to map, until a new game starts.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Progress {
    /// Whether the player took a secret exit since starting the game or
    /// last dying; the episode map splats the secret level then. Source:
    /// `didsecret`.
    pub(crate) did_secret: bool,
    /// The maps that the player has finished, whether they died since or not.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) finished_maps: BTreeSet<LumpName>,
}
