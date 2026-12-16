//! Loading a level from mounted resources, as a new game starts it.

use std::sync::Arc;

use redlink_resources::{
    DecodedMap, LumpName, Palette, ResourceError, ResourceStore,
    WallTextureCatalog,
};
use thiserror::Error;

use super::{RuntimeLevel, RuntimeMapError, SkillLevel};
use crate::compat::{CompatibilityProfile, compatibility_for_map};

/// How a level starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelOptions {
    pub skill: SkillLevel,
    /// Leave the monsters out. Source: `-nomonsters`.
    pub no_monsters: bool,
    pub fast: bool,
    pub respawn: bool,
}

/// A level loaded from mounted resources and started as a new game.
pub struct LoadedLevel {
    pub map: Arc<DecodedMap>,
    /// The rules the map runs under, chosen from its own evidence.
    pub profile: CompatibilityProfile,
    /// The wall textures the map names.
    pub textures: WallTextureCatalog,
    pub level: RuntimeLevel,
}

/// Why a level could not load.
#[derive(Debug, Error)]
pub enum LevelLoadError {
    #[error("the selected map {0} is not present in the mounted WADs")]
    MissingMap(LumpName),
    #[error(transparent)]
    Resource(#[from] ResourceError),
    #[error(transparent)]
    RuntimeMap(#[from] RuntimeMapError),
}

impl RuntimeLevel {
    /// Decodes `map_name` from `resources`, chooses its compatibility profile
    /// and starts it as a new game. `palette` decodes the map's wall
    /// textures; `on_status` hears each stage as it begins.
    pub fn load(
        resources: &ResourceStore,
        map_name: LumpName,
        palette: &Palette,
        options: LevelOptions,
        on_status: &mut dyn FnMut(&'static str),
    ) -> Result<LoadedLevel, LevelLoadError> {
        let marker = resources
            .find_map(map_name)
            .ok_or(LevelLoadError::MissingMap(map_name))?;
        on_status("Parsing map");
        let map = Arc::new(resources.decode_map(marker)?);
        let data = map.map_data();
        // Compatibility selection (complevel and per-map metadata) is future
        // work. Until then, use vanilla Doom 1.9 action rules for classic
        // maps. Map-size limits are not part of this compatibility profile.
        let profile =
            compatibility_for_map(CompatibilityProfile::DEFAULT, &data);
        on_status("Decoding map textures");
        let textures = resources.decode_wall_textures_for_map(&map, palette)?;
        on_status("Building runtime level");
        let mut level = Self::from_map_data(&data, profile, &|name| {
            textures.side_height(name)
        })?;
        level.set_monsters_enabled(!options.no_monsters);
        level.fast = options.fast;
        level.respawn = options.respawn;
        if let Some(iwad) = resources.base_iwad_profile() {
            level.set_missing_weapons(iwad.missing_weapons);
            level.missing_things = iwad.missing_things;
        }
        level.start_new_game(options.skill);
        Ok(LoadedLevel { map, profile, textures, level })
    }
}
