//! Starting a level built from map data as a new game.

use redlink_definitions::{IwadProfile, LumpName, MapData};

use super::{RuntimeLevel, RuntimeMapError, SkillLevel};
use crate::compat::{CompatibilityProfile, compatibility_for_map};

/// How a level starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelOptions {
    /// Difficulty used to filter things and apply skill-specific rules.
    pub skill: SkillLevel,
    /// Leave the monsters out. Source: `-nomonsters`.
    pub no_monsters: bool,
    /// Whether fast-monster state timings and movement are enabled.
    pub fast: bool,
    /// Whether killed monsters may respawn.
    pub respawn: bool,
}

impl RuntimeLevel {
    /// Builds the level from `map`, chooses its compatibility profile and
    /// starts it as a new game. `texture_height` gives a wall texture's
    /// height by name and `switch_pairs` the switch textures, as for
    /// [`RuntimeLevel::from_map_data`]; `iwad` names the weapons and things
    /// the base game lacks.
    pub fn start(
        map: &MapData,
        texture_height: &dyn Fn(Option<LumpName>) -> Option<u16>,
        switch_pairs: &[[LumpName; 2]],
        options: LevelOptions,
        iwad: Option<&IwadProfile>,
    ) -> Result<Self, RuntimeMapError> {
        let mut level = Self::from_map_data(
            map,
            Self::start_profile(map),
            texture_height,
            switch_pairs,
        )?;
        level.set_monsters_enabled(!options.no_monsters);
        level.fast = options.fast;
        level.respawn = options.respawn;
        if let Some(iwad) = iwad {
            level.set_missing_weapons(iwad.missing_weapons);
            level.set_mission(iwad.mission);
            level.missing_things = iwad.missing_things;
        }
        level.start_new_game(options.skill);
        Ok(level)
    }

    /// The compatibility profile [`Self::start`] chooses for `map`, which
    /// decides where the switch pairs to give it come from. See the
    /// [crate example](crate).
    #[must_use]
    pub fn start_profile(map: &MapData) -> CompatibilityProfile {
        // Compatibility selection (complevel and per-map metadata) is future
        // work. Until then, use vanilla Doom 1.9 action rules for classic
        // maps. Map-size limits are not part of this compatibility profile.
        compatibility_for_map(CompatibilityProfile::DEFAULT, map)
    }
}
