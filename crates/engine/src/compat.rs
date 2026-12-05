//! Which rules interpret a map's specials.
//!
//! A profile has two independent axes. The game family decides which
//! special numbering exists at all. The compatibility level orders the
//! engine generations that changed or extended the rules within a family.
//! Behavior that differs between generations should ask the profile through
//! a named predicate rather than comparing levels at the call site.

/// Game whose rules a map was made for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameFamily {
    /// Doom, Doom II, Final Doom, Freedoom and Chex Quest, which share one
    /// special numbering.
    Doom,
    Heretic,
    Hexen,
    Strife,
}

/// Historical engine generation or named feature-standard profile.
///
/// The variants are not an ordered capability ladder. A port's numeric
/// complevels are aliases for some of these profiles, not universal IDs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatLevel {
    /// Doom 1.2, before line specials 99–141 existed.
    Doom12,
    /// Doom 1.666, which added line specials 99–141.
    Doom1666,
    /// Doom and Doom II 1.9.
    Doom19,
    UltimateDoom,
    FinalDoom,
    /// Boom 2.02: generalized line and sector specials.
    Boom,
    Mbf,
    Mbf21,
    /// The ID24 feature specification. It has no action parameters yet.
    Id24,
}

/// Named map/gameplay feature standard, independent of engine map limits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatibilityStandard {
    /// Original Doom-family actions, including the release-specific variants
    /// in [`CompatLevel`]. Redlink always loads these maps limit-removing.
    Vanilla,
    /// Boom 2.02 features.
    Boom,
    /// Marine's Best Friend features.
    Mbf,
    /// MBF21 specification features.
    Mbf21,
    /// ID24 specification features.
    Id24,
}

impl CompatLevel {
    /// The named standard represented by this engine-generation profile.
    #[must_use]
    pub const fn standard(self) -> CompatibilityStandard {
        match self {
            Self::Doom12
            | Self::Doom1666
            | Self::Doom19
            | Self::UltimateDoom
            | Self::FinalDoom => CompatibilityStandard::Vanilla,
            Self::Boom => CompatibilityStandard::Boom,
            Self::Mbf => CompatibilityStandard::Mbf,
            Self::Mbf21 => CompatibilityStandard::Mbf21,
            Self::Id24 => CompatibilityStandard::Id24,
        }
    }

    /// Whether Redlink has any parameter set for the selected standard.
    /// This is deliberately separate from partial action coverage within a
    /// configured standard. MBF, MBF21, and ID24 remain named standards but
    /// cannot yet configure a runtime map.
    #[must_use]
    pub const fn has_parameters(self) -> bool {
        !matches!(self, Self::Mbf | Self::Mbf21 | Self::Id24)
    }
}

/// Rules used to translate and execute one map's specials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompatibilityProfile {
    pub game: GameFamily,
    pub level: CompatLevel,
}

impl CompatibilityProfile {
    /// Doom 1.9 rules. Vanilla maps are always limit-removing; this profile
    /// does not restore original map-size limits.
    pub const DEFAULT: Self =
        Self { game: GameFamily::Doom, level: CompatLevel::Doom19 };

    #[must_use]
    pub const fn new(game: GameFamily, level: CompatLevel) -> Self {
        Self { game, level }
    }

    /// Whether classic line specials 99–141 exist.
    #[must_use]
    pub fn has_doom_1666_specials(self) -> bool {
        matches!(
            self.level,
            CompatLevel::Doom1666
                | CompatLevel::Doom19
                | CompatLevel::UltimateDoom
                | CompatLevel::FinalDoom
                | CompatLevel::Boom
                | CompatLevel::Mbf
                | CompatLevel::Mbf21
        )
    }

    /// Whether a tagged action on a line with tag 0 selects every sector
    /// whose tag is 0. Classic engines do; Boom made such lines inert.
    #[must_use]
    pub fn zero_tag_selects_untagged_sectors(self) -> bool {
        matches!(
            self.level,
            CompatLevel::Doom12
                | CompatLevel::Doom1666
                | CompatLevel::Doom19
                | CompatLevel::UltimateDoom
                | CompatLevel::FinalDoom
        )
    }

    /// Classic sectors share one owner slot across floor and ceiling movers.
    #[must_use]
    pub fn shares_sector_mover_slot(self) -> bool {
        self.zero_tag_selects_untagged_sectors()
    }

    /// Whether Boom's `ANIMATED` and `SWITCHES` lumps, when present,
    /// replace the built-in animated ranges and switch pairs.
    #[must_use]
    pub fn has_texture_definition_lumps(self) -> bool {
        matches!(
            self.level,
            CompatLevel::Boom | CompatLevel::Mbf | CompatLevel::Mbf21
        )
    }

    /// Whether Boom generalized line and sector specials exist.
    #[must_use]
    pub fn has_generalized_specials(self) -> bool {
        matches!(
            self.level,
            CompatLevel::Boom | CompatLevel::Mbf | CompatLevel::Mbf21
        )
    }
}

impl CompatibilityProfile {
    /// Adjusts the game family for evidence the map itself carries: Strife
    /// maps use the Doom layout with their own special numbering.
    #[must_use]
    pub fn for_map(self, map: &redlink_resources::DecodedMap) -> Self {
        if map.is_strife() {
            Self { game: GameFamily::Strife, ..self }
        } else {
            self
        }
    }
}

impl Default for CompatibilityProfile {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
    };

    #[test]
    fn historical_doom_levels_are_vanilla_standard_variants() {
        for level in [
            CompatLevel::Doom12,
            CompatLevel::Doom1666,
            CompatLevel::Doom19,
            CompatLevel::UltimateDoom,
            CompatLevel::FinalDoom,
        ] {
            assert_eq!(level.standard(), CompatibilityStandard::Vanilla);
        }
    }

    #[test]
    fn later_feature_standards_remain_distinct() {
        assert_eq!(CompatLevel::Boom.standard(), CompatibilityStandard::Boom);
        assert_eq!(CompatLevel::Mbf.standard(), CompatibilityStandard::Mbf);
        assert_eq!(CompatLevel::Mbf21.standard(), CompatibilityStandard::Mbf21);
        assert_eq!(CompatLevel::Id24.standard(), CompatibilityStandard::Id24);
    }

    #[test]
    fn unconfigured_standards_have_no_runtime_parameters() {
        for level in [CompatLevel::Mbf, CompatLevel::Mbf21, CompatLevel::Id24] {
            let profile = CompatibilityProfile::new(GameFamily::Doom, level);
            assert!(!profile.level.has_parameters());
        }
    }

    #[test]
    fn default_profile_selects_vanilla_doom_19() {
        assert_eq!(CompatibilityProfile::DEFAULT.level, CompatLevel::Doom19);
        assert_eq!(
            CompatibilityProfile::DEFAULT.level.standard(),
            CompatibilityStandard::Vanilla
        );
    }
}
