//! Starting a level built from map data as a new game.

use redlink_definitions::{GameDefinitions, IwadProfile, LumpName, MapData};
use serde::{Deserialize, Serialize};

use super::{RuntimeLevel, RuntimeMapError, SkillLevel};
use crate::compat::{
    CompatLevel, CompatibilityProfile, GameFamily, compatibility_for_map,
};

/// How a level starts.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_definitions::GameDefinitions;
/// use redlink_engine::{CompatLevel, LevelOptions, RuntimeLevel, SkillLevel, WeaponType};
///
/// let map = room::map();
/// let profile = RuntimeLevel::start_profile(&map, CompatLevel::Doom19);
/// // Built but not started, a level has no monsters yet.
/// let game = GameDefinitions::builtin();
/// let built = RuntimeLevel::from_map_data(&map, profile, game, &|_| None, &[])?;
/// assert_eq!(built.actors().count(), 0);
/// assert!(std::ptr::eq(built.definitions(), game));
///
/// let skill = SkillLevel::from_number(4);
/// assert_eq!((skill, skill.number()), (SkillLevel::Hard, 4));
/// let options = LevelOptions { skill, no_monsters: true, ..Default::default() };
/// let mut level = RuntimeLevel::start(&map, profile, game, &|_| None, &[], options, None)?;
/// assert_eq!((level.options(), level.skill()), (options, skill));
/// assert!(!level.monsters_enabled());
/// // Found or killed so far, and how many there are.
/// assert_eq!(level.kill_totals(), (0, 0));
/// assert_eq!(level.item_totals(), (0, 1));
/// assert_eq!(level.secret_totals(), (0, 1));
///
/// // The same level again, now with its imp.
/// level.set_monsters_enabled(true);
/// level.start_new_game(SkillLevel::Medium);
/// assert_eq!(level.kill_totals(), (0, 1));
/// println!("{} random numbers drawn", level.random_draws());
///
/// // These rules can change during play.
/// level.set_ghost_monsters(false);
/// assert!(!level.ghost_monsters());
/// level.set_missing_weapons(&[WeaponType::SuperShotgun]);
/// assert_eq!(level.missing_weapons(), [WeaponType::SuperShotgun]);
/// let mut flags = level.profile().flags;
/// flags.infinitely_tall_things = false;
/// level.set_compatibility_flags(flags);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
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
    /// Builds the level from `map` under `profile`, usually the one from
    /// [`Self::start_profile`], to play with `definitions`, and starts it as a new
    /// game. `texture_height`
    /// gives a wall texture's height by name and `switch_pairs` the switch
    /// textures, as for [`Self::from_map_data`]; `iwad` names the weapons and
    /// things the base game lacks. See the [example](Self).
    ///
    /// # Errors
    ///
    /// Fails as [`Self::from_map_data`] does.
    pub fn start(
        map: &MapData,
        profile: CompatibilityProfile,
        definitions: &'static GameDefinitions,
        texture_height: &dyn Fn(Option<LumpName>) -> Option<u16>,
        switch_pairs: &[[LumpName; 2]],
        options: LevelOptions,
        iwad: Option<&IwadProfile>,
    ) -> Result<Self, RuntimeMapError> {
        let mut level = Self::from_map_data(
            map,
            profile,
            definitions,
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
        level.log_start(&map.name);
        Ok(level)
    }

    /// The profile to start `map` with at `level`, the level its WAD was made
    /// for. It also decides where the switch pairs for [`Self::start`] come
    /// from. See the [crate example](crate).
    #[must_use]
    pub fn start_profile(
        map: &MapData,
        level: CompatLevel,
    ) -> CompatibilityProfile {
        let profile = CompatibilityProfile::new(GameFamily::Doom, level);
        compatibility_for_map(profile, map)
    }
}
