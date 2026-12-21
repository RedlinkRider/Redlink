//! Selects compatibility rules using evidence from the map.

use redlink_definitions::MapData;

pub use redlink_definitions::{
    CompatLevel, CompatibilityFlags, CompatibilityProfile,
    CompatibilityStandard, GameFamily,
};

/// Adjusts the selected profile when the map comes from Strife.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{CompatibilityProfile, GameFamily, compatibility_for_map};
///
/// let mut map = room::map();
/// let doom = CompatibilityProfile::DEFAULT;
/// assert_eq!(compatibility_for_map(doom, &map), doom);
/// map.strife = true;
/// assert_eq!(compatibility_for_map(doom, &map).game, GameFamily::Strife);
/// ```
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
