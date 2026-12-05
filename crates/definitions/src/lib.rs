//! Shared game identity and compatibility profile definitions.

#![forbid(unsafe_code)]

mod compat;
mod map_titles;

pub use compat::{
    CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
};

pub use map_titles::classic_map_title;

/// A known IWAD identity, independent of gameplay compatibility rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IwadProfile {
    /// Stable identifier used in diagnostics.
    pub id: &'static str,
    /// Human-readable name for this edition.
    pub display_name: &'static str,
    /// Episode title pictures this edition's menu is expected to provide.
    /// Other optional menu pictures are resolved from the mounted resources.
    pub episode_title_pictures: &'static [&'static str],
}
