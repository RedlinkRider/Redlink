//! Shared game identity, actor definitions, map records and compatibility rules.
//!
//! Normalize directory names before interpreting them. Map naming alone does
//! not establish a map's format or compatibility profile.
//!
//! ```
//! # fn main() -> Result<(), redlink_definitions::LumpNameError> {
//! use redlink_definitions::{LumpName, parse_episode_map};
//!
//! let name: LumpName = "e1m2".parse()?;
//! assert_eq!(parse_episode_map(name.as_str()), Some((1, 2)));
//! assert_eq!(name, LumpName::parse("E1M2")?);
//! assert_eq!(name, LumpName::parse("E1M2\0X")?);
//! assert!(LumpName::parse("TOO-LONG!").is_err());
//! # Ok(())
//! # }
//! ```
//!
//! See [`actors`] for weapon and actor state lookup.

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links
)]

pub mod actors;
mod cast_call;
mod compat;
mod finale_definitions;
mod finales;
mod game_definitions;
mod game_messages;
mod interlevel_definitions;
mod intermission_maps;
mod language;
mod lump_name;
mod map;
mod map_entries;
mod map_titles;
pub mod menu_text;
mod music;
mod par_times;
mod sound;
mod switches;
mod title_pages;
pub use sound::{SoundEffect, SoundPriority};

pub use cast_call::{CAST_CALL, CastMember, cast_sound};
pub use compat::{
    CompatLevel, CompatOption, CompatOptions, CompatibilityFlags,
    CompatibilityProfile, CompatibilityStandard, GENERALIZED_LINE_SPECIALS,
    GameFamily, is_boom_line_special, is_boom_sector_special,
};
pub use finale_definitions::{
    BunnyScrollDefinition, CastEntry, CastFrame, FinaleDefinition, FinaleKind,
};
pub use finales::{FinaleText, finale_text};
pub use game_definitions::{
    ActorDefinition, ActorSounds, AmmoDefinition, AmmoSource, Cheat,
    FirstStates, GameDefinitions, ItemPickup, MiscDefinition, NameTable,
    Respawning, SoundId, SpriteId, State, StateArguments, StateId, ThingGroups,
    WeaponChoice, WeaponDefinition, WeaponFirstStates,
};
pub use game_messages::GameMessage;
pub use interlevel_definitions::{
    InterlevelAnimation, InterlevelCondition, InterlevelDefinition,
    InterlevelDuration, InterlevelFrame, InterlevelLayer,
};
pub use intermission_maps::{
    EpisodeMap, IntermissionAnimation, IntermissionAnimationKind,
    episode_animation_lump, episode_map,
};
pub use language::{GameMission, common_string, is_string_name};
pub use lump_name::{LumpName, LumpNameError};
pub use map::{
    MapData, MapFormat, MapLinedef, MapNode, MapNodeChild, MapSector, MapSeg,
    MapSidedef, MapSubsector, MapThing, MapVertex,
    resolve_base_subsector_sector,
};
pub use map_entries::{
    Boss, BossAction, Ending, EpisodeList, MapEntry, MapEpisode, Permission,
    Setting,
};
pub use map_titles::classic_map_title;
pub use music::{classic_cheat_music, classic_level_music};
pub use par_times::par_seconds;
pub use switches::{classic_switch_pairs, switch_pair};
pub use title_pages::{
    COMMERCIAL_TITLE_PAGES, REGISTERED_TITLE_PAGES, RETAIL_TITLE_PAGES,
    TitlePage,
};

/// Map naming and exit progression scheme used by an IWAD.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapNamingScheme {
    /// Doom's episode maps (`E1M1`, `E1M2`, ...).
    Episodes,
    /// Doom II and Freedoom Phase 2 numbered maps (`MAP01`, `MAP02`, ...).
    Numbered,
}

/// The episode and map numbers of an `E#M#` name, both counted from 1.
/// See the [example](crate).
#[must_use]
pub fn parse_episode_map(name: &str) -> Option<(u8, u8)> {
    let &[b'E', episode @ b'1'..=b'4', b'M', map @ b'1'..=b'9'] =
        name.as_bytes()
    else {
        return None;
    };
    Some((episode - b'0', map - b'0'))
}

/// A known IWAD identity, independent of gameplay compatibility rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IwadProfile {
    /// Stable identifier used in diagnostics.
    pub id: &'static str,
    /// Map naming scheme used by this IWAD's maps and exits.
    pub map_naming_scheme: MapNamingScheme,
    /// The source-name prefix of this edition's map titles: `HUSTR_` for
    /// Doom and Doom II, `THUSTR_` for TNT, `PHUSTR_` for Plutonia.
    pub map_title_prefix: &'static str,
    /// Human-readable name for this edition.
    pub display_name: &'static str,
    /// Episode title pictures this edition's menu is expected to provide.
    /// Other optional menu pictures are resolved from the mounted resources.
    pub episode_title_pictures: &'static [&'static str],
    /// Weapons this edition lacks, which the player never selects. Source:
    /// the `gamemode` checks in `P_PlayerThink` and `P_CheckAmmo`.
    pub missing_weapons: &'static [actors::WeaponType],
    /// Editor numbers of things this edition lacks, which its maps do not
    /// place.
    pub missing_things: &'static [u16],
    /// The pages the title screen cycles through.
    pub title_pages: &'static [TitlePage],
    /// The game whose original strings this edition uses.
    pub mission: GameMission,
    /// Whether this is the shareware edition, which plays no PWADs.
    /// Source: `gamemode == shareware` in `D_DoomMain`.
    pub shareware: bool,
}
