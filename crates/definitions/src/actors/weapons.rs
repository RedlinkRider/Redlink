//! Weapons and their ammunition.

use serde::{Deserialize, Serialize};

use super::ActorClass;

/// Classic ammunition types. Source: `ammotype_t`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AmmoType {
    /// Pistol and chaingun rounds.
    Bullets,
    /// Shotgun shells.
    Shells,
    /// Rocket launcher ammunition.
    Rockets,
    /// Plasma rifle and BFG ammunition.
    Cells,
}

/// The player's weapons. Source: `weapontype_t`; DECORATE: the weapon
/// class names.
///
/// ```
/// use redlink_definitions::actors::{ActorClass, AmmoType, WeaponType};
///
/// let weapon = WeaponType::SuperShotgun;
/// assert_eq!(weapon.ammo_type(), Some(AmmoType::Shells));
/// assert_eq!(WeaponType::Fist.ammo_type(), None);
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

    /// The ammunition this weapon uses; `None` for melee weapons.
    /// See the [example](Self).
    #[must_use]
    pub const fn ammo_type(self) -> Option<AmmoType> {
        match self {
            Self::Fist | Self::Chainsaw => None,
            Self::Pistol | Self::Chaingun => Some(AmmoType::Bullets),
            Self::Shotgun | Self::SuperShotgun => Some(AmmoType::Shells),
            Self::RocketLauncher => Some(AmmoType::Rockets),
            Self::PlasmaRifle | Self::Bfg9000 => Some(AmmoType::Cells),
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
