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

/// Engine generation, oldest first. The names follow the widely used
/// complevel vocabulary so they can map onto `-complevel` later.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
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
}

/// Rules used to translate and execute one map's specials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompatibilityProfile {
    pub game: GameFamily,
    pub level: CompatLevel,
}

impl CompatibilityProfile {
    /// Doom rules at the most capable level, so maps for any generation
    /// load. Behavior Redlink has not implemented at that level is absent,
    /// not emulated from an older one.
    pub const DEFAULT: Self =
        Self { game: GameFamily::Doom, level: CompatLevel::Mbf21 };

    #[must_use]
    pub const fn new(game: GameFamily, level: CompatLevel) -> Self {
        Self { game, level }
    }

    /// Whether classic line specials 99–141 exist.
    #[must_use]
    pub fn has_doom_1666_specials(self) -> bool {
        self.level >= CompatLevel::Doom1666
    }

    /// Whether a tagged action on a line with tag 0 selects every sector
    /// whose tag is 0. Classic engines do; Boom made such lines inert.
    #[must_use]
    pub fn zero_tag_selects_untagged_sectors(self) -> bool {
        self.level < CompatLevel::Boom
    }

    /// Classic sectors share one owner slot across floor and ceiling movers.
    #[must_use]
    pub fn shares_sector_mover_slot(self) -> bool {
        self.level < CompatLevel::Boom
    }

    /// Whether Boom's `ANIMATED` and `SWITCHES` lumps, when present,
    /// replace the built-in animated ranges and switch pairs.
    #[must_use]
    pub fn has_texture_definition_lumps(self) -> bool {
        self.level >= CompatLevel::Boom
    }

    /// Whether Boom generalized line and sector specials exist.
    #[must_use]
    pub fn has_generalized_specials(self) -> bool {
        self.level >= CompatLevel::Boom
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
