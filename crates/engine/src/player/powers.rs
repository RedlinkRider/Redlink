//! Power-ups the player holds, each running down by itself.

pub(super) const INVULNERABILITY_TICS: u16 = 30 * 35;
pub(super) const INVISIBILITY_TICS: u16 = 60 * 35;
pub(super) const RADIATION_SUIT_TICS: u16 = 60 * 35;
pub(super) const LIGHT_AMPLIFICATION_TICS: u16 = 120 * 35;

/// Active Doom power-up state, with timed effects measured in classic tics.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlayerPowers {
    pub(super) invulnerability_tics: u16,
    pub(super) invisibility_tics: u16,
    pub(super) radiation_suit_tics: u16,
    pub(super) light_amplification_tics: u16,
    /// Tics since berserk was taken, counting up; 0 without it. Source:
    /// `powers[pw_strength]`.
    pub(super) berserk_tics: u16,
    pub(super) computer_map: bool,
}

impl PlayerPowers {
    pub(super) const fn new() -> Self {
        Self {
            invulnerability_tics: 0,
            invisibility_tics: 0,
            radiation_suit_tics: 0,
            light_amplification_tics: 0,
            berserk_tics: 0,
            computer_map: false,
        }
    }

    #[must_use]
    /// Remaining invulnerability in tics.
    pub const fn invulnerability_tics(self) -> u16 {
        self.invulnerability_tics
    }

    #[must_use]
    /// Remaining invisibility in tics.
    pub const fn invisibility_tics(self) -> u16 {
        self.invisibility_tics
    }

    #[must_use]
    /// Remaining radiation suit protection in tics.
    pub const fn radiation_suit_tics(self) -> u16 {
        self.radiation_suit_tics
    }

    #[must_use]
    /// Remaining light amplification in tics.
    pub const fn light_amplification_tics(self) -> u16 {
        self.light_amplification_tics
    }

    #[must_use]
    /// Whether punches receive the berserk damage multiplier.
    pub const fn berserk(self) -> bool {
        self.berserk_tics > 0
    }

    /// Tics since berserk was taken; 0 without it.
    #[must_use]
    pub const fn berserk_tics(self) -> u16 {
        self.berserk_tics
    }

    #[must_use]
    /// Whether the player has the computer area map.
    pub const fn computer_map(self) -> bool {
        self.computer_map
    }

    pub(super) fn advance(&mut self, elapsed_tics: u16) {
        self.invulnerability_tics =
            self.invulnerability_tics.saturating_sub(elapsed_tics);
        self.invisibility_tics =
            self.invisibility_tics.saturating_sub(elapsed_tics);
        self.radiation_suit_tics =
            self.radiation_suit_tics.saturating_sub(elapsed_tics);
        self.light_amplification_tics =
            self.light_amplification_tics.saturating_sub(elapsed_tics);
        if self.berserk_tics > 0 {
            self.berserk_tics = self.berserk_tics.saturating_add(elapsed_tics);
        }
    }
}
