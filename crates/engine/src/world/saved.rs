//! A world in a saved game.

use serde::{Deserialize, Serialize};

use super::World;
use crate::level::{LevelOptions, RestoreError, SavedLevel};
use crate::tic_command::DoubleClick;
use crate::{PlayerBody, SectorMovers};

/// What play has changed in a [`World`], to save and to go on from later.
///
/// It holds no map: load the same map again, start it with
/// [`Self::options`], and put the saved world over it. Compatibility flags and
/// [`RuntimeLevel::ghost_monsters`](crate::RuntimeLevel::ghost_monsters) are
/// not in it, so the new level's apply. Serde writes and reads it.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{PlayerCommand, RestoreError, SavedWorld};
///
/// let mut world = room::world()?;
/// world.use_line_from_front(2);
/// for _ in 0..20 {
///     world.tick(PlayerCommand::default(), false);
/// }
/// let file = serde_json::to_string(&world.save())?;
///
/// let saved: SavedWorld = serde_json::from_str(&file)?;
/// assert_eq!(saved.options(), world.level().options());
/// let mut restored = room::world()?;
/// restored.restore(saved)?;
/// assert_eq!(restored.movers().level_tics(), 20);
/// assert_eq!(restored.movers().active_count(), 1); // The door still opens.
///
/// // A save of another map does not fit.
/// let other = file.replace("\"map_thing\":1", "\"map_thing\":99");
/// let error = room::world()?.restore(serde_json::from_str(&other)?);
/// assert_eq!(error, Err(RestoreError::NotInMap { kind: "thing", index: 99 }));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Deserialize, Serialize)]
pub struct SavedWorld {
    level: SavedLevel,
    movers: SectorMovers,
    body: PlayerBody,
    forward_clicks: DoubleClick,
    strafe_clicks: DoubleClick,
}

impl SavedWorld {
    /// The options the saved level was played with. See the [example](Self).
    #[must_use]
    pub const fn options(&self) -> LevelOptions {
        self.level.options
    }
}

impl World {
    /// Everything play has changed, to go on from later. Call it between two
    /// tics. See the [example](SavedWorld).
    #[must_use]
    pub fn save(&self) -> SavedWorld {
        SavedWorld {
            level: self.level.save(),
            movers: self.movers.clone(),
            body: self.body,
            forward_clicks: self.forward_clicks,
            strafe_clicks: self.strafe_clicks,
        }
    }

    /// Goes on from `saved`. This world must be newly started from the map
    /// the save was made on. Whether it is paused does not change.
    /// See the [example](SavedWorld).
    ///
    /// # Errors
    ///
    /// Fails if the save is damaged or refers to something the map does not
    /// have. This world is then of no use: part of it may have changed.
    pub fn restore(&mut self, saved: SavedWorld) -> Result<(), RestoreError> {
        let SavedWorld { level, movers, body, forward_clicks, strafe_clicks } =
            saved;
        movers.check_restored(&self.level)?;
        self.level.restore(level)?;
        self.movers = movers;
        self.body = body;
        self.body.restore_weapon_states(self.level.definitions())?;
        self.body.set_missing_weapons(self.level.missing_weapons());
        self.pending_use = false;
        self.forward_clicks = forward_clicks;
        self.strafe_clicks = strafe_clicks;
        Ok(())
    }
}
