//! Weapons and their ammunition.

use serde::{Deserialize, Serialize};

use super::ActorClass;

/// Classic ammunition types, in the order of their numbers. Source:
/// `ammotype_t`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AmmoType {
    /// Pistol and chaingun rounds.
    Bullets,
    /// Shotgun shells.
    Shells,
    /// Plasma rifle and BFG ammunition.
    Cells,
    /// Rocket launcher ammunition.
    Rockets,
}

impl AmmoType {
    /// Every ammunition type, by number.
    ///
    /// ```
    /// use redlink_definitions::actors::AmmoType;
    ///
    /// assert_eq!(AmmoType::ALL[2], AmmoType::Cells);
    /// ```
    pub const ALL: [Self; 4] =
        [Self::Bullets, Self::Shells, Self::Cells, Self::Rockets];
}

/// The player's weapons. Source: `weapontype_t`; DECORATE: the weapon
/// class names.
///
/// ```
/// use redlink_definitions::actors::{ActorClass, WeaponType};
///
/// let weapon = WeaponType::SuperShotgun;
/// assert_eq!(weapon.class(), ActorClass::SuperShotgun);
/// ```
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum WeaponType {
    /// Fist weapon.
    Fist,
    /// Pistol weapon.
    Pistol,
    /// Shotgun weapon.
    Shotgun,
    /// Chaingun weapon.
    Chaingun,
    /// Rocket launcher weapon.
    RocketLauncher,
    /// Plasma rifle weapon.
    PlasmaRifle,
    /// BFG 9000 weapon.
    Bfg9000,
    /// Chainsaw weapon.
    Chainsaw,
    /// Super shotgun weapon.
    SuperShotgun,
}

impl WeaponType {
    /// Every weapon type, in `weapontype_t` order.
    pub const ALL: [Self; 9] = [
        Self::Fist,
        Self::Pistol,
        Self::Shotgun,
        Self::Chaingun,
        Self::RocketLauncher,
        Self::PlasmaRifle,
        Self::Bfg9000,
        Self::Chainsaw,
        Self::SuperShotgun,
    ];

    /// The class holding this weapon's states. See the [example](Self).
    #[must_use]
    pub const fn class(self) -> ActorClass {
        match self {
            Self::Fist => ActorClass::Fist,
            Self::Pistol => ActorClass::Pistol,
            Self::Shotgun => ActorClass::Shotgun,
            Self::Chaingun => ActorClass::Chaingun,
            Self::RocketLauncher => ActorClass::RocketLauncher,
            Self::PlasmaRifle => ActorClass::PlasmaRifle,
            Self::Bfg9000 => ActorClass::Bfg9000,
            Self::Chainsaw => ActorClass::Chainsaw,
            Self::SuperShotgun => ActorClass::SuperShotgun,
        }
    }
}

/// Weapon classes whose pictures are loaded.
pub const WEAPONS: [ActorClass; 9] = [
    ActorClass::Fist,
    ActorClass::Pistol,
    ActorClass::Shotgun,
    ActorClass::Chaingun,
    ActorClass::RocketLauncher,
    ActorClass::PlasmaRifle,
    ActorClass::Bfg9000,
    ActorClass::Chainsaw,
    ActorClass::SuperShotgun,
];

/// One of MBF21's flags of a weapon.
///
/// ```
/// use redlink_definitions::actors::WeaponFlag;
///
/// assert_eq!(WeaponFlag::from_name("silent"), Some(WeaponFlag::Silent));
/// assert_eq!(WeaponFlag::Silent.bit(), 2);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum WeaponFlag {
    /// Nothing the player hurts is pushed while this is in hand, as with the
    /// chainsaw.
    NoThrust = 0x1,
    /// Firing it alerts no monsters.
    Silent = 0x2,
    /// Waits for a new press of attack after a change to it, as the rocket
    /// launcher.
    NoAutoFire = 0x4,
    /// Monsters take it for a melee weapon and may keep away.
    FleeMelee = 0x8,
    /// Ammunition for another weapon may change it.
    AutoSwitchFrom = 0x10,
    /// No ammunition changes to it.
    NoAutoSwitchTo = 0x20,
}

/// The names patches give the flags.
const FLAG_NAMES: [(&str, WeaponFlag); 6] = [
    ("NOTHRUST", WeaponFlag::NoThrust),
    ("SILENT", WeaponFlag::Silent),
    ("NOAUTOFIRE", WeaponFlag::NoAutoFire),
    ("FLEEMELEE", WeaponFlag::FleeMelee),
    ("AUTOSWITCHFROM", WeaponFlag::AutoSwitchFrom),
    ("NOAUTOSWITCHTO", WeaponFlag::NoAutoSwitchTo),
];

impl WeaponFlag {
    /// The flag a patch calls `name`, in any case. See the [example](Self).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        FLAG_NAMES
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|&(_, flag)| flag)
    }

    /// Its bit in a number that has them all. See the [example](Self).
    #[must_use]
    pub const fn bit(self) -> u32 {
        self as u32
    }
}

/// MBF21's flags of a weapon. The original keeps these rules for single
/// weapons.
///
/// ```
/// use redlink_definitions::GameDefinitions;
/// use redlink_definitions::actors::{WeaponFlag, WeaponFlags, WeaponType};
///
/// let saw = GameDefinitions::builtin().weapon(WeaponType::Chainsaw);
/// assert!(saw.flags.has(WeaponFlag::NoThrust));
/// assert!(!saw.flags.has(WeaponFlag::Silent));
/// assert_eq!(WeaponFlags::from_bits(0x29), saw.flags);
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WeaponFlags(u32);

impl WeaponFlags {
    /// The flags with their bits in `bits`. See the [example](Self).
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Whether `flag` is among them. See the [example](Self).
    #[must_use]
    pub const fn has(self, flag: WeaponFlag) -> bool {
        self.0 & flag.bit() != 0
    }
}
