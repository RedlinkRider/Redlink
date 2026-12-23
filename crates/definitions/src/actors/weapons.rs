//! Weapons, their ammunition and the states they show in the player's view.

use serde::{Deserialize, Serialize};

use super::{ActorClass, StateSequence};

/// Ammunition a weapon uses and the states it shows in the player's view.
/// DECORATE: `Weapon.AmmoType1`, `Weapon.AmmoUse1` and the weapon state
/// labels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WeaponDefinition {
    /// `None` for weapons that use no ammunition.
    pub ammo_type: Option<AmmoType>,
    /// Ammunition used per attack.
    pub ammo_use: u8,
    /// Weapon sequences shown in first-person view.
    pub states: WeaponStates,
}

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
/// use redlink_definitions::actors::{AmmoType, WeaponType};
///
/// let weapon = WeaponType::SuperShotgun;
/// assert_eq!(weapon.ammo_type(), Some(AmmoType::Shells));
/// assert_eq!(WeaponType::Fist.ammo_type(), None);
///
/// let states = weapon.class().definition().weapon.map(|it| it.states);
/// let states = states.ok_or("not a weapon")?;
/// assert_eq!(states.sequences().next(), Some(&states.select));
/// # Ok::<(), &'static str>(())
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

/// State sequences of a weapon in the player's view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WeaponStates {
    /// Raise the newly selected weapon.
    pub select: StateSequence,
    /// Lower the outgoing weapon.
    pub deselect: StateSequence,
    /// Wait for input between attacks.
    pub ready: StateSequence,
    /// Run one attack.
    pub fire: StateSequence,
    /// The muzzle flash drawn over the weapon.
    pub flash: Option<StateSequence>,
}

impl WeaponStates {
    /// Every defined sequence, starting with `Select`.
    /// See the [example](WeaponType).
    pub fn sequences(&self) -> impl Iterator<Item = &StateSequence> {
        [
            Some(&self.select),
            Some(&self.deselect),
            Some(&self.ready),
            Some(&self.fire),
            self.flash.as_ref(),
        ]
        .into_iter()
        .flatten()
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
