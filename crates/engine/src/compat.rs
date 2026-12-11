//! Selects compatibility rules using evidence from the decoded map.

use redlink_resources::DecodedMap;

pub use redlink_definitions::{
    CompatLevel, CompatibilityFlags, CompatibilityProfile,
    CompatibilityStandard, GameFamily,
};

/// Adjusts the selected profile when the decoded map identifies Strife.
#[must_use]
pub fn compatibility_for_map(
    profile: CompatibilityProfile,
    map: &DecodedMap,
) -> CompatibilityProfile {
    if map.is_strife() {
        CompatibilityProfile { game: GameFamily::Strife, ..profile }
    } else {
        profile
    }
}
