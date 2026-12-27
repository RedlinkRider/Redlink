//! Rules that a WAD sets for itself in its `OPTIONS` lump.

use super::CompatibilityStandard;

/// An entry of the `OPTIONS` lump that brings back a behavior of the original
/// when it is on.
///
/// Only the entries whose behavior Redlink has are here. Source: MBF's
/// `comp` array and the MBF21 specification of the lump.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CompatOption {
    /// `comp_blazing`: blazing doors sound twice as they shut.
    Blazing,
    /// `comp_doorlight`: doors light no tagged sectors.
    DoorLight,
    /// `comp_doorstuck`: monsters get stuck in door tracks.
    DoorStuck,
    /// `comp_floors`: floors and ceilings pass through what is in their way.
    Floors,
    /// `comp_god`: god mode has limits.
    God,
    /// `comp_model`: a sector may be its own neighbor, and similar quirks.
    Model,
    /// `comp_pain`: pain elementals stop at 20 lost souls.
    Pain,
    /// `comp_skull`: pain elementals spit lost souls past walls.
    Skull,
    /// `comp_stairs`: stairs count busy sectors as steps.
    Stairs,
    /// `comp_telefrag`: monsters telefrag on MAP30 alone, but all of them.
    Telefrag,
    /// `comp_vile`: arch-viles raise crushed corpses as ghosts.
    Vile,
    /// `comp_zerotags`: lines without a tag act on sectors without one.
    ZeroTags,
    /// `comp_zombie`: dead players can leave the level.
    Zombie,
}

/// The options by their names in the lump.
const NAMES: [(&str, CompatOption); 13] = [
    ("comp_blazing", CompatOption::Blazing),
    ("comp_doorlight", CompatOption::DoorLight),
    ("comp_doorstuck", CompatOption::DoorStuck),
    ("comp_floors", CompatOption::Floors),
    ("comp_god", CompatOption::God),
    ("comp_model", CompatOption::Model),
    ("comp_pain", CompatOption::Pain),
    ("comp_skull", CompatOption::Skull),
    ("comp_stairs", CompatOption::Stairs),
    ("comp_telefrag", CompatOption::Telefrag),
    ("comp_vile", CompatOption::Vile),
    ("comp_zerotags", CompatOption::ZeroTags),
    ("comp_zombie", CompatOption::Zombie),
];

impl CompatOption {
    /// The option called `name` in the lump, in any case.
    /// See the [example](CompatOptions).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        NAMES
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|&(_, option)| option)
    }

    /// Whether the original's behavior is in use under `standard` when the
    /// WAD does not say.
    pub(super) const fn default_under(
        self,
        standard: CompatibilityStandard,
    ) -> bool {
        match standard {
            CompatibilityStandard::Vanilla => true,
            CompatibilityStandard::Boom => {
                matches!(self, Self::Telefrag | Self::Zombie)
            }
            CompatibilityStandard::Mbf => false,
            CompatibilityStandard::Mbf21 | CompatibilityStandard::Id24 => {
                matches!(self, Self::Zombie)
            }
        }
    }

    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// What a WAD's `OPTIONS` lump says about each [`CompatOption`].
///
/// ```
/// use redlink_definitions::{
///     CompatLevel, CompatOption, CompatOptions, CompatibilityProfile, GameFamily,
/// };
///
/// let vile = CompatOption::from_name("comp_vile").unwrap();
/// let options = CompatOptions::default().with(vile, true);
/// assert_eq!(options.get(vile), Some(true));
/// assert_eq!(options.get(CompatOption::Pain), None);
///
/// let mbf21 = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Mbf21);
/// assert!(!mbf21.crushed_corpses_rise_as_ghosts());
/// assert!(mbf21.with_options(options).crushed_corpses_rise_as_ghosts());
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CompatOptions {
    /// The bits of the options that the WAD sets.
    set: u32,
    /// The bits of those it turns on.
    on: u32,
}

impl CompatOptions {
    /// Nothing set: every option is as the level has it.
    pub(super) const NONE: Self = Self { set: 0, on: 0 };

    /// These options with `option` turned on or off.
    /// See the [example](Self).
    #[must_use]
    pub const fn with(self, option: CompatOption, on: bool) -> Self {
        let bit = option.bit();
        Self {
            set: self.set | bit,
            on: if on { self.on | bit } else { self.on & !bit },
        }
    }

    /// Whether the WAD turns `option` on or off, or [`None`] when it does not
    /// say. See the [example](Self).
    #[must_use]
    pub const fn get(self, option: CompatOption) -> Option<bool> {
        if self.set & option.bit() == 0 {
            None
        } else {
            Some(self.on & option.bit() != 0)
        }
    }
}
