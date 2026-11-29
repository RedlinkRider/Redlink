//! Translation from source special numbers into the semantic model.
//!
//! Each numbering scheme has its own module. The dispatcher selects the
//! scheme from the map format and [`CompatibilityProfile`]; a number no
//! active scheme defines becomes [`LineAction::Unknown`] and has no effect.
//! Hexen, Heretic, Strife and UDMF namespaces have no translator yet.

mod boom;
mod doom;

use redlink_resources::MapFormat;

use super::action::{
    ActionFamily, Activation, ActiveDoorUse, DoorAction, DoorKind, KeyColor,
    KeyItem, KeyLock, LightEffect, LineAction, LineSpecial, SectorDamage,
    SectorSpecial, SectorTarget, SuitProtection, TimedDoor, Trigger,
};
use super::profile::{CompatibilityProfile, GameFamily};

/// Seconds in `count` classic 35 Hz tics.
fn tics(count: u32) -> f64 {
    f64::from(count) / 35.0
}

fn doom_rules(format: MapFormat, profile: CompatibilityProfile) -> bool {
    format == MapFormat::Doom && profile.game == GameFamily::Doom
}

/// Translates a line special number for a map of `format`.
#[must_use]
pub fn translate_line_special(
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
    if profile.has_generalized_specials() && boom::is_generalized_line(raw) {
        boom::line_special(raw)
    } else {
        doom::line_special(raw, profile)
    }
}

/// Translates a sector special number for a map of `format`.
#[must_use]
pub fn translate_sector_special(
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
        boom::sector_special(raw)
    } else {
        doom::sector_special(raw)
    }
}

#[cfg(test)]
mod tests;
