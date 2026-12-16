//! Selects compatibility rules using evidence from the map.

use redlink_definitions::MapData;

pub use redlink_definitions::{
    CompatLevel, CompatibilityFlags, CompatibilityProfile,
    CompatibilityStandard, GameFamily,
};

/// Adjusts the selected profile when the map comes from Strife.
#[must_use]
pub fn compatibility_for_map(
    profile: CompatibilityProfile,
    map: &MapData,
) -> CompatibilityProfile {
    if map.strife {
        CompatibilityProfile { game: GameFamily::Strife, ..profile }
    } else {
        profile
    }
}
