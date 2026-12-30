//! Choosing the catalog that translates a line or sector special.

use redlink_definitions::{GENERALIZED_LINE_SPECIALS, MapFormat};

use super::{LineSpecial, SectorSpecial, boom, doom, id24};
use crate::compat::{CompatibilityProfile, GameFamily};

fn doom_rules(format: MapFormat, profile: CompatibilityProfile) -> bool {
    format == MapFormat::Doom && profile.game == GameFamily::Doom
}

/// Decode a line-special number under the map format and compatibility profile.
///
/// ```
/// use redlink_definitions::{GENERALIZED_LINE_SPECIALS, MapFormat};
/// use redlink_engine::{Activation, CompatibilityProfile, LineAction, decode_line_special};
///
/// let special = decode_line_special(1, MapFormat::Doom, CompatibilityProfile::DEFAULT);
/// assert!(matches!(special.action, LineAction::Door(_)));
/// assert!(special.trigger.is_some_and(|trigger| trigger.activation == Activation::Manual));
/// ```
#[must_use]
pub fn decode_line_special(
    raw: i32,
    format: MapFormat,
    profile: CompatibilityProfile,
) -> LineSpecial {
    if raw == 0 {
        return LineSpecial::NONE;
    }
    if !doom_rules(format, profile) {
        return LineSpecial::unknown(raw);
    }
    let doom = || doom::line_special(raw, profile);
    if !profile.has_generalized_specials() {
        doom()
    } else if GENERALIZED_LINE_SPECIALS.contains(&raw) {
        boom::line_special(raw)
    } else {
        // Maps for MBF21 use ID24's lines too, and no other number clashes.
        let id24 = profile
            .has_mbf21_specials()
            .then(|| id24::numbered_line_special(raw));
        id24.flatten()
            .or_else(|| boom::numbered_line_special(raw, profile))
            .unwrap_or_else(doom)
    }
}

/// Decode a sector-special number under the map format and compatibility profile.
///
/// ```
/// use redlink_definitions::MapFormat;
/// use redlink_engine::{CompatibilityProfile, decode_sector_special};
///
/// let decode = |raw| {
///     decode_sector_special(raw, MapFormat::Doom, CompatibilityProfile::DEFAULT)
/// };
/// assert!(decode(9).secret);
/// assert_eq!(decode(5).damage.map(|damage| damage.amount), Some(10));
/// ```
#[must_use]
pub fn decode_sector_special(
    raw: i32,
    format: MapFormat,
    profile: CompatibilityProfile,
) -> SectorSpecial {
    if raw == 0 {
        return SectorSpecial::NONE;
    }
    if !doom_rules(format, profile) {
        return SectorSpecial { raw, recognized: false, ..SectorSpecial::NONE };
    }
    if profile.has_generalized_specials() && raw >= 32 {
        boom::sector_special(raw, profile)
    } else {
        doom::sector_special(raw)
    }
}

#[cfg(test)]
mod tests;
