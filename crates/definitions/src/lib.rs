//! Shared game identity and compatibility profile definitions.

#![forbid(unsafe_code)]

mod compat;
mod map_titles;

pub use compat::{
    CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
};

pub use map_titles::classic_map_title;

/// Campaign map organization used to resolve episode or numbered exits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CampaignLayout {
    /// Doom's episode maps (`E1M1`, `E1M2`, ...).
    Episodes,
    /// Doom II and Freedoom Phase 2 numbered maps (`MAP01`, `MAP02`, ...).
    Numbered,
}

/// A known IWAD identity, independent of gameplay compatibility rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IwadProfile {
    /// Stable identifier used in diagnostics.
    pub id: &'static str,
    /// Map progression family for this distinct IWAD profile.
    pub campaign_layout: CampaignLayout,
    /// Human-readable name for this edition.
    pub display_name: &'static str,
    /// Episode title pictures this edition's menu is expected to provide.
    /// Other optional menu pictures are resolved from the mounted resources.
    pub episode_title_pictures: &'static [&'static str],
}
