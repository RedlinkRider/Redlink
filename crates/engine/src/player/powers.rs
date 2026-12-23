//! Power-ups the player holds, each running down by itself.

use serde::{Deserialize, Serialize};

pub(super) const INVULNERABILITY_TICS: u16 = 30 * 35;
pub(super) const INVISIBILITY_TICS: u16 = 60 * 35;
pub(super) const RADIATION_SUIT_TICS: u16 = 60 * 35;
pub(super) const LIGHT_AMPLIFICATION_TICS: u16 = 120 * 35;

/// Active Doom power-up state, with timed effects measured in classic tics.
///
/// Cheats give powers too, and powers change how the view is drawn:
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{BeholdPower, PlayerBody, TintStrength};
///
/// let mut player = PlayerBody::spawn(&room::level()?)?;
/// assert_eq!((player.fixed_colormap(), player.view_palette()), (None, 0));
///
/// player.toggle_power(BeholdPower::Invisibility);
/// player.toggle_power(BeholdPower::LightAmplification);
/// player.toggle_power(BeholdPower::RadiationSuit);
/// let powers = player.inventory().powers();
/// assert_eq!(powers.invisibility_tics(), 60 * 35);
/// assert_eq!(powers.light_amplification_tics(), 120 * 35);
/// assert_eq!(powers.radiation_suit_tics(), 60 * 35);
/// assert!(player.weapon_fuzz());
/// assert_eq!(player.fixed_colormap(), Some(1)); // Nearly full brightness.
/// assert_eq!(player.view_palette(), 13); // Green.
///
/// player.toggle_power(BeholdPower::Invulnerability);
/// assert!(player.inventory().powers().invulnerability_tics() > 0);
/// assert_eq!(player.fixed_colormap(), Some(32)); // Inverse greys.
/// assert_eq!(player.fixed_colormap_without_inverse(), Some(1));
///
/// player.toggle_power(BeholdPower::Strength);
/// player.toggle_power(BeholdPower::ComputerMap);
/// let powers = player.inventory().powers();
/// assert!(powers.berserk() && powers.computer_map());
/// assert_eq!(powers.berserk_tics(), 1);
/// // Berserk reddens the view, unless the player turned tints down.
/// assert!((1..=8).contains(&player.view_palette()));
/// let none = TintStrength { damage: 0.0, pickup: 0.0 };
/// assert_eq!(player.view_palette_with(none), 13);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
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
    /// Remaining invulnerability in tics. See the [example](Self).
    pub const fn invulnerability_tics(self) -> u16 {
        self.invulnerability_tics
    }

    #[must_use]
    /// Remaining invisibility in tics. See the [example](Self).
    pub const fn invisibility_tics(self) -> u16 {
        self.invisibility_tics
    }

    #[must_use]
    /// Remaining radiation suit protection in tics. See the [example](Self).
    pub const fn radiation_suit_tics(self) -> u16 {
        self.radiation_suit_tics
    }

    #[must_use]
    /// Remaining light amplification in tics. See the [example](Self).
    pub const fn light_amplification_tics(self) -> u16 {
        self.light_amplification_tics
    }

    #[must_use]
    /// Whether punches receive the berserk damage multiplier.
    /// See the [example](Self).
    pub const fn berserk(self) -> bool {
        self.berserk_tics > 0
    }

    /// Tics since berserk was taken; 0 without it. See the [example](Self).
    #[must_use]
    pub const fn berserk_tics(self) -> u16 {
        self.berserk_tics
    }

    #[must_use]
    /// Whether the player has the computer area map. See the [example](Self).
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
